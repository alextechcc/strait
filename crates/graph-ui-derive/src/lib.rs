//! `#[derive(Interface)]` for structs and enums, and `#[runner]` for the `impl` that holds
//! a runner's `run`. See graph-ui.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Ts;
use quote::{format_ident, quote};
use syn::{parse_macro_input, Data, DeriveInput, Fields, FnArg, ImplItem, ItemImpl, Pat, ReturnType, Type};

/// The editor, the JSON written and the JSON read of some fields. `bind` names each field's
/// variable (`f0`, `f1`, … or the field's own name), which `to` reads by reference and
/// `from` builds; `v` is the JSON value read.
struct Body {
    ui: Ts,
    to: Ts,
    from: Ts,
    pattern: Ts,
}

fn body(fields: &Fields, path: Ts, struct_name: Option<&str>) -> Body {
    match fields {
        Fields::Unit => Body {
            ui: quote!(::graph_ui::Ui::Unit),
            to: quote!(::graph_ui::Json::Null),
            from: quote!({
                let _ = v;
                #path
            }),
            pattern: quote!(),
        },
        Fields::Named(named) => {
            // a field marked `#[interface(skip)]` is no part of the value: not shown, not
            // written, and its `Default` when read
            let skipped = |f: &syn::Field| {
                f.attrs.iter().any(|a| a.path().is_ident("interface") && a.parse_args::<syn::Ident>().is_ok_and(|i| i == "skip"))
            };
            let shown: Vec<&syn::Field> = named.named.iter().filter(|f| !skipped(f)).collect();
            let skip_ids: Vec<_> = named.named.iter().filter(|f| skipped(f)).map(|f| f.ident.clone().unwrap()).collect();
            let ids: Vec<_> = shown.iter().map(|f| f.ident.clone().unwrap()).collect();
            let names: Vec<String> = ids.iter().map(|i| i.to_string().trim_start_matches("r#").to_string()).collect();
            let tys: Vec<_> = shown.iter().map(|f| &f.ty).collect();
            let name = struct_name.unwrap_or("");
            Body {
                ui: quote!(::graph_ui::Ui::Struct {
                    name: #name.to_string(),
                    fields: vec![#((#names.to_string(), <#tys as ::graph_ui::Interface>::interface())),*],
                }),
                to: quote!(::graph_ui::Json::Obj(vec![#((#names.to_string(), ::graph_ui::Interface::to_json(#ids))),*])),
                from: quote!({
                    if !matches!(v, ::graph_ui::Json::Obj(_)) {
                        return Err(::graph_ui::Error::new(format!("expected an object of fields, got {}", v.kind())));
                    }
                    #path { #(#ids: match v.get(#names) {
                        Some(x) => <#tys as ::graph_ui::Interface>::from_json(x).map_err(|e| e.in_field(#names))?,
                        None => return Err(::graph_ui::Error::new("this field is not given").in_field(#names)),
                    },)* #(#skip_ids: ::core::default::Default::default(),)* }
                }),
                pattern: quote!({ #(#ids,)* #(#skip_ids: _,)* }),
            }
        }
        Fields::Unnamed(un) => {
            let n = un.unnamed.len();
            let ids: Vec<_> = (0..n).map(|k| format_ident!("f{k}")).collect();
            let tys: Vec<_> = un.unnamed.iter().map(|f| &f.ty).collect();
            let pattern = quote!((#(#ids),*));
            // a tuple struct: an object of the fields `0`, `1`, …
            if let Some(name) = struct_name {
                let names: Vec<String> = (0..n).map(|k| k.to_string()).collect();
                return Body {
                    ui: quote!(::graph_ui::Ui::Struct {
                        name: #name.to_string(),
                        fields: vec![#((#names.to_string(), <#tys as ::graph_ui::Interface>::interface())),*],
                    }),
                    to: quote!(::graph_ui::Json::Obj(vec![#((#names.to_string(), ::graph_ui::Interface::to_json(#ids))),*])),
                    from: quote!(#path(#(match v.get(#names) {
                        Some(x) => <#tys as ::graph_ui::Interface>::from_json(x).map_err(|e| e.in_field(#names))?,
                        None => return Err(::graph_ui::Error::new("this field is not given").in_field(#names)),
                    }),*)),
                    pattern,
                };
            }
            // a variant's one field is its body; several are a tuple
            if n == 1 {
                let ty = tys[0];
                return Body {
                    ui: quote!(<#ty as ::graph_ui::Interface>::interface()),
                    to: quote!(::graph_ui::Interface::to_json(f0)),
                    from: quote!(#path(<#ty as ::graph_ui::Interface>::from_json(v)?)),
                    pattern,
                };
            }
            let ks: Vec<usize> = (0..n).collect();
            Body {
                ui: quote!(::graph_ui::Ui::Tuple(vec![#(<#tys as ::graph_ui::Interface>::interface()),*])),
                to: quote!(::graph_ui::Json::Arr(vec![#(::graph_ui::Interface::to_json(#ids)),*])),
                from: quote!({
                    let xs = match v {
                        ::graph_ui::Json::Arr(xs) if xs.len() == #n => xs,
                        other => return Err(::graph_ui::Error::new(format!("expected a list of {}, got {}", #n, other.kind()))),
                    };
                    #path(#(<#tys as ::graph_ui::Interface>::from_json(&xs[#ks]).map_err(|e| e.in_item(#ks))?),*)
                }),
                pattern,
            }
        }
    }
}

#[proc_macro_derive(Interface, attributes(interface))]
pub fn derive_interface(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let ident = &input.ident;
    let name = ident.to_string();
    let mut generics = input.generics.clone();
    for p in generics.type_params_mut() {
        p.bounds.push(syn::parse_quote!(::graph_ui::Interface));
    }
    let (impl_g, ty_g, where_g) = generics.split_for_impl();
    let (ui, to, from) = match &input.data {
        // a value of a checked set (`#[interface(new)] pub struct Count(i32)`, its field
        // private): edited and written as the value it holds, and read through its `new`,
        // which refuses a value not in the set
        Data::Struct(s)
            if matches!(&s.fields, Fields::Unnamed(u) if u.unnamed.len() == 1)
                && input.attrs.iter().any(|a| {
                    a.path().is_ident("interface")
                        && a.parse_args::<syn::Ident>().is_ok_and(|i| i == "new")
                }) =>
        {
            let ty = &s.fields.iter().next().unwrap().ty;
            (
                quote!(<#ty as ::graph_ui::Interface>::interface()),
                quote!(::graph_ui::Interface::to_json(&self.0)),
                quote!(#ident::new(<#ty as ::graph_ui::Interface>::from_json(v)?)
                    .map_err(|e| ::graph_ui::Error::new(e.to_string()))),
            )
        }
        Data::Struct(s) => {
            let b = body(&s.fields, quote!(#ident), Some(&name));
            let (ui, to, from, pattern) = (b.ui, b.to, b.from, b.pattern);
            // a unit struct is one value
            (ui, quote!({ let #ident #pattern = self; #to }), quote!(Ok(#from)))
        }
        Data::Enum(e) => {
            let mut uis = Vec::new();
            let mut tos = Vec::new();
            let mut froms = Vec::new();
            let mut names = Vec::new();
            for v in &e.variants {
                let vi = &v.ident;
                let vn = vi.to_string();
                let b = body(&v.fields, quote!(#ident::#vi), None);
                let (ui, to, from, pattern) = (b.ui, b.to, b.from, b.pattern);
                uis.push(quote!((#vn.to_string(), #ui)));
                tos.push(if matches!(v.fields, Fields::Unit) {
                    quote!(#ident::#vi => ::graph_ui::Json::Str(#vn.to_string()))
                } else {
                    quote!(#ident::#vi #pattern => ::graph_ui::Json::Obj(vec![(#vn.to_string(), #to)]))
                });
                froms.push(quote!(#vn => (|| -> Result<Self, ::graph_ui::Error> { Ok(#from) })().map_err(|e| e.in_field(#vn))));
                names.push(vn);
            }
            let list = names.join(", ");
            (
                quote!(::graph_ui::Ui::Enum { name: #name.to_string(), variants: vec![#(#uis),*] }),
                quote!(match self { #(#tos),* }),
                quote!({
                    // `"Name"` for a variant with nothing more, `{"Name": body}` otherwise
                    let null = ::graph_ui::Json::Null;
                    let (variant, v): (&str, &::graph_ui::Json) = match v {
                        ::graph_ui::Json::Str(s) => (s.as_str(), &null),
                        ::graph_ui::Json::Obj(fs) if fs.len() == 1 => (fs[0].0.as_str(), &fs[0].1),
                        other => return Err(::graph_ui::Error::new(format!(
                            "expected a variant of {} (\"Name\" or {{\"Name\": …}}), got {}", #name, other.kind()))),
                    };
                    match variant {
                        #(#froms,)*
                        other => Err(::graph_ui::Error::new(format!("{} has no variant {other} (it has {})", #name, #list))),
                    }
                }),
            )
        }
        Data::Union(_) => {
            return syn::Error::new_spanned(ident, "a union has no Interface: which field holds is not one field")
                .to_compile_error()
                .into()
        }
    };
    quote! {
        impl #impl_g ::graph_ui::Interface for #ident #ty_g #where_g {
            fn interface() -> ::graph_ui::Ui {
                // (met again inside itself, it is a reference to itself)
                ::graph_ui::named(concat!(module_path!(), "::", #name), #name, || #ui)
            }
            fn to_json(&self) -> ::graph_ui::Json { #to }
            #[allow(unreachable_code, unused_variables)]
            fn from_json(v: &::graph_ui::Json) -> Result<Self, ::graph_ui::Error> { #from }
        }
    }
    .into()
}

/// On `impl App { fn run(&mut self, a: A, b: &str) -> Out { … } }`: writes `Runner` for
/// `App`. Each parameter after `&mut self` is an input, by its name; a parameter taken by
/// reference (`&str`, `&[T]`, `&T`) is read as its owned type and lent. `#[runner(state)]`
/// also shows the struct itself after each run (it must be an `Interface`; a field of it
/// marked `#[interface(skip)]` is not shown, and is its `Default` when a state is restored).
/// A `fn ran(&self) -> &graph_ui::Ran` in the impl says, with each run's answer, what the run
/// worked out.
#[proc_macro_attribute]
pub fn runner(attr: TokenStream, item: TokenStream) -> TokenStream {
    let with_state = match attr.to_string().trim() {
        "" => false,
        "state" => true,
        _ => {
            return syn::Error::new(proc_macro2::Span::call_site(), "#[runner] or #[runner(state)]")
                .to_compile_error()
                .into()
        }
    };
    let imp = parse_macro_input!(item as ItemImpl);
    let self_ty = &imp.self_ty;
    let (impl_g, _, where_g) = imp.generics.split_for_impl();
    let run = imp.items.iter().find_map(|i| match i {
        ImplItem::Fn(f) if f.sig.ident == "run" => Some(f),
        _ => None,
    });
    let Some(run) = run else {
        return syn::Error::new_spanned(self_ty, "#[runner] needs `fn run(&mut self, …)` in this impl")
            .to_compile_error()
            .into();
    };
    if !matches!(run.sig.inputs.first(), Some(FnArg::Receiver(r)) if r.reference.is_some() && r.mutability.is_some()) {
        return syn::Error::new_spanned(&run.sig, "`run` takes `&mut self` first: the struct is the state it keeps")
            .to_compile_error()
            .into();
    }
    let mut names = Vec::new();
    let mut owned = Vec::new();
    let mut args = Vec::new();
    for (k, a) in run.sig.inputs.iter().skip(1).enumerate() {
        let FnArg::Typed(pt) = a else { continue };
        let Pat::Ident(pi) = &*pt.pat else {
            return syn::Error::new_spanned(&pt.pat, "an input needs a name: write `name: Type`")
                .to_compile_error()
                .into();
        };
        let var = format_ident!("input{k}");
        names.push(pi.ident.to_string().trim_start_matches("r#").to_string());
        // a parameter by reference is read as what owns it, and lent
        match &*pt.ty {
            Type::Reference(r) => {
                let inner = &*r.elem;
                let own: Type = match inner {
                    Type::Path(p) if p.path.is_ident("str") => syn::parse_quote!(::std::string::String),
                    Type::Slice(s) => {
                        let e = &s.elem;
                        syn::parse_quote!(::std::vec::Vec<#e>)
                    }
                    other => other.clone(),
                };
                owned.push(own);
                args.push(if r.mutability.is_some() { quote!(&mut #var) } else { quote!(&#var) });
            }
            other => {
                owned.push(other.clone());
                args.push(quote!(#var));
            }
        }
    }
    let vars: Vec<_> = (0..names.len()).map(|k| format_ident!("input{k}")).collect();
    let out: Type = match &run.sig.output {
        ReturnType::Default => syn::parse_quote!(()),
        ReturnType::Type(_, t) => (**t).clone(),
    };
    // `fn ran(&self) -> &graph_ui::Ran` in the impl: what each run worked out, with its answer
    let has_ran = imp.items.iter().any(|i| matches!(i, ImplItem::Fn(f) if f.sig.ident == "ran"));
    let ran = if has_ran {
        quote! {
            fn ran_json(&self) -> Option<::graph_ui::Json> { Some(::graph_ui::ran_json(self.ran())) }
        }
    } else {
        quote!()
    };
    let state = if with_state {
        quote! {
            fn state_ui() -> Option<::graph_ui::Ui> { Some(<Self as ::graph_ui::Interface>::interface()) }
            fn state_json(&self) -> Option<::graph_ui::Json> { Some(::graph_ui::Interface::to_json(self)) }
            fn restore_json(&mut self, state: &::graph_ui::Json) -> Result<(), ::graph_ui::Error> {
                *self = <Self as ::graph_ui::Interface>::from_json(state)?;
                Ok(())
            }
        }
    } else {
        quote!()
    };
    quote! {
        #imp
        impl #impl_g ::graph_ui::Runner for #self_ty #where_g {
            fn inputs() -> Vec<(&'static str, ::graph_ui::Ui)> {
                vec![#((#names, <#owned as ::graph_ui::Interface>::interface())),*]
            }
            fn starts() -> Vec<Option<::graph_ui::Json>> {
                #[allow(unused_imports)]
                use ::graph_ui::start::{ViaDefault as _, ViaNothing as _};
                vec![#((&&::graph_ui::start::Start::<#owned>::new()).start()),*]
            }
            fn output() -> ::graph_ui::Ui { <#out as ::graph_ui::Interface>::interface() }
            #[allow(unused_mut)]
            fn run_json(&mut self, inputs: &::graph_ui::Json) -> Result<::graph_ui::Json, ::graph_ui::Error> {
                #(let mut #vars = match inputs.get(#names) {
                    Some(x) => <#owned as ::graph_ui::Interface>::from_json(x).map_err(|e| e.in_field(#names))?,
                    None => return Err(::graph_ui::Error::new("this input is not given").in_field(#names)),
                };)*
                let out: #out = self.run(#(#args),*);
                Ok(::graph_ui::Interface::to_json(&out))
            }
            #state
            #ran
        }
    }
    .into()
}

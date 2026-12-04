//! `Interface` (crate graph-ui) for what a struct Rust sees takes and gives: the types of
//! its inputs and outputs get `#[derive(::graph_ui::Interface)]`, so that a program that
//! drives the struct from outside (the notebook's runner) can draw an editor for each input
//! and show each output. Asked for, never written by default: only a crate that depends on
//! graph-ui pays for it.
//!
//! The types are the public ones a caller writes values of: every `pub enum`, and every
//! `pub struct` that has no lifetime and whose fields are all `pub` (`…Inputs`, `…Outputs`,
//! the structs of a choice) or that has none (a tag), and every value of a checked set
//! (`pub struct Count(i32)`, read through its `new`). The struct that runs (`Scale`), whose
//! fields are its own, and the borrowed view of its outputs are left as they are.
//!
//! The target: `tests/targets/thermostat_ui.rs`.

use proc_macro2::TokenStream;
use syn::visit_mut::VisitMut;

/// Whether this item is one a caller writes values of (see the module's words).
fn crosses_the_door(vis: &syn::Visibility, generics: &syn::Generics, fields: Option<&syn::Fields>) -> bool {
    if !matches!(vis, syn::Visibility::Public(_)) || generics.lifetimes().next().is_some() {
        return false;
    }
    match fields {
        None | Some(syn::Fields::Unit) => true,
        // a value of a checked set: its one field is its own, read through its `new`
        Some(syn::Fields::Unnamed(u))
            if u.unnamed.len() == 1 && matches!(u.unnamed[0].vis, syn::Visibility::Inherited) =>
        {
            true
        }
        Some(fs) => fs.iter().all(|f| matches!(f.vis, syn::Visibility::Public(_))),
    }
}

struct Add(Vec<String>);

impl VisitMut for Add {
    fn visit_item_mut(&mut self, it: &mut syn::Item) {
        let derive: syn::Attribute = syn::parse_quote!(#[derive(::graph_ui::Interface)]);
        match it {
            syn::Item::Enum(e) if crosses_the_door(&e.vis, &e.generics, None) => {
                e.attrs.push(derive);
                self.0.push(e.ident.to_string());
            }
            syn::Item::Struct(s) if crosses_the_door(&s.vis, &s.generics, Some(&s.fields)) => {
                s.attrs.push(derive);
                // a value of a checked set is read through its `new`
                if matches!(&s.fields, syn::Fields::Unnamed(_)) {
                    s.attrs.push(syn::parse_quote!(#[interface(new)]));
                }
                self.0.push(s.ident.to_string());
            }
            _ => {}
        }
        syn::visit_mut::visit_item_mut(self, it);
    }
}

/// The expansion with `Interface` derived for the types that cross the door, and the names
/// of those types. An expansion that is not items (an error it carries) is given back as
/// it is.
pub fn with_interface(expansion: TokenStream) -> (TokenStream, Vec<String>) {
    let Ok(mut file) = syn::parse2::<syn::File>(expansion.clone()) else {
        return (expansion, Vec::new());
    };
    let mut add = Add(Vec::new());
    add.visit_file_mut(&mut file);
    (quote::ToTokens::to_token_stream(&file), add.0)
}

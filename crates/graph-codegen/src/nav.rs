//! Navigation anchors. Rust tooling resolves a token of the macro's input through the
//! identifier in the expansion that carries its span. The graph proper has dissolved the
//! program's names, so this emits a dead function that mirrors its scopes: every binder is
//! a `let` at its own span and every use is a read at the use's span. Go-to-definition,
//! find-references and rename then work inside `graph!`; a use of an `extern` item is a
//! reference to the Rust item itself, so it lands in Rust.

use proc_macro2::{Ident, Span, TokenStream, TokenTree};
use quote::quote;
use std::collections::HashMap;

/// Where the source writes the outputs of a struct Rust runs: their accessors are spanned
/// there, so that a use in Rust goes to the statement in the macro.
#[derive(Default)]
pub struct SourceSpans {
    /// Keyed by the span of the struct's name: where each output is written, and the name.
    outputs: HashMap<String, (HashMap<String, Span>, Span)>,
}

impl SourceSpans {
    /// Where the outputs of a struct Rust runs are written.
    pub fn add_outputs(&mut self, export: Span, keys: &[(String, Span)]) {
        self.outputs.insert(
            format!("{export:?}"),
            (keys.iter().cloned().collect(), export),
        );
    }
    pub fn output(&self, export: Span, name: &str) -> Span {
        match self.outputs.get(&format!("{export:?}")) {
            Some((keys, binder)) => keys.get(name).copied().unwrap_or(*binder),
            None => export,
        }
    }
}

/// Prelude names that are a Rust type: a use shows that type and goes to it.
pub(crate) fn prelude_type(n: &str) -> Option<TokenStream> {
    Some(match n {
        "Float64" => quote!(f64),
        "Float32" => quote!(f32),
        "Bool" => quote!(bool),
        "Int8" => quote!(i8),
        "Int16" => quote!(i16),
        "Int32" => quote!(i32),
        "Int64" => quote!(i64),
        "UInt8" => quote!(u8),
        "UInt16" => quote!(u16),
        "UInt32" => quote!(u32),
        "UInt64" => quote!(u64),
        "Mismatch" => quote!(::graph_runtime::Mismatch),
        _ => return None,
    })
}

pub(crate) fn respan_last(path: &TokenStream, span: Span) -> TokenStream {
    let mut toks: Vec<TokenTree> = path.clone().into_iter().collect();
    if let Some(TokenTree::Ident(i)) = toks.last_mut() {
        i.set_span(span);
    }
    toks.into_iter().collect()
}

pub(crate) fn ident(name: &str, span: Span) -> Option<Ident> {
    // names that are not valid Rust identifiers have no anchor
    // nor names that Rust reads as its own patterns in a `let`
    if name == "_"
        || name == "self"
        || name == "Self"
        || name == "crate"
        || name == "super"
        || matches!(name, "None" | "Some" | "Ok" | "Err")
    {
        return None;
    }
    // plain where Rust allows it: a raw identifier is not found by find-references
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let r = std::panic::catch_unwind(|| Ident::new(name, span))
        .or_else(|_| std::panic::catch_unwind(|| Ident::new_raw(name, span)));
    std::panic::set_hook(prev);
    r.ok()
}

/// Navigation for a program in the book's notation: filled in by `book_nav`.
pub fn book_anchors(b: &graph_compiler::book::lower::BookItems) -> TokenStream {
    crate::book::nav(b)
}

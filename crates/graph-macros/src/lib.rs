//! `graph!`: a thin wrapper over the compiler library. It reads a program written as
//! `Language.md` describes it.

use proc_macro::TokenStream;

/// Compile a program written as `Language.md` describes it into Rust items (book section
/// 12): every name it defines becomes a Rust item of the same name.
#[proc_macro]
pub fn graph(input: TokenStream) -> TokenStream {
    let dir = std::env::var_os("CARGO_MANIFEST_DIR").map(std::path::PathBuf::from);
    graph_codegen::book_expand(input.into(), dir).into()
}

/// The same as `graph!`, under the name it had while the book's notation was built beside
/// the earlier one. Deprecated: write `graph!`.
#[proc_macro]
pub fn graph_book(input: TokenStream) -> TokenStream {
    graph(input)
}

/// The library's definitions (`library.graph`, read by the compiler) as Rust items, one per
/// name, each documented with its statement: what go-to-definition on a library name in a
/// program lands on (`graph_std::library`).
#[proc_macro]
pub fn library_anchors(_input: TokenStream) -> TokenStream {
    graph_codegen::library_anchors().into()
}

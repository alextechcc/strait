//! `graph!`: a thin wrapper over the compiler library. It reads a program written as
//! the book (`book/src`) describes it.

use proc_macro::TokenStream;

/// Compile a program written as the book (`book/src`) describes it into Rust items (the book's
/// chapter Rust): every name it defines becomes a Rust item of the same name.
#[proc_macro]
pub fn graph(input: TokenStream) -> TokenStream {
    let dir = std::env::var_os("CARGO_MANIFEST_DIR").map(std::path::PathBuf::from);
    let source = graph_codegen::Source::tokens(input.into()).relative_to(dir);
    graph_codegen::expand(source, graph_codegen::Tooling::With).into()
}

/// The library's definitions (`library.graph`, read by the compiler) as Rust items, one per
/// name, each documented with its statement: what go-to-definition on a library name in a
/// program lands on (`graph::library`).
#[proc_macro]
pub fn library_anchors(_input: TokenStream) -> TokenStream {
    graph_codegen::library_anchors().into()
}

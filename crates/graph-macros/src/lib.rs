//! `graph!`: a thin wrapper over the compiler library.

use proc_macro::TokenStream;

/// Compile one unit of the graph language into Rust items (specification section 15).
#[proc_macro]
pub fn graph(input: TokenStream) -> TokenStream {
    let dir = std::env::var_os("CARGO_MANIFEST_DIR").map(std::path::PathBuf::from);
    graph_codegen::expand(input.into(), dir).into()
}

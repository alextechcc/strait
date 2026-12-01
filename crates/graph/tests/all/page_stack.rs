//! The reactive page (book section 15) compiles within the stack rustc gives a procedural
//! macro (8 MiB): `graph!` runs on that stack.

#[test]
fn the_page_compiles_on_an_8_mib_stack() {
    let src = include_str!("../../examples/reactive_page/page.graph");
    let r = std::thread::Builder::new()
        .stack_size(8 << 20)
        .spawn(move || {
            let ts: proc_macro2::TokenStream = src.parse().expect("tokens");
            // its `include` is relative to its own directory
            let dir =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/reactive_page");
            let mut c = graph_compiler::Source::tokens(ts)
                .relative_to(Some(dir))
                .lower()
                .map_err(|d| d.message.clone())?;
            graph_codegen::generate(&mut c, graph_codegen::Tooling::With)
                .map(|_| ())
                .map_err(|d| d.message.clone())
        })
        .unwrap()
        .join();
    assert!(r.is_ok(), "the compile overflowed its stack");
    r.unwrap().expect("the page compiles");
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    /// The same, as `reactive_page.rs` writes it: the file included, a scope of its own.
    #[test]
    #[ignore = "slow: the full tier"]
    fn the_included_page_compiles_on_an_8_mib_stack() {
        let r = std::thread::Builder::new()
            .stack_size(8 << 20)
            .spawn(move || {
                let ts: proc_macro2::TokenStream = "include \"examples/reactive_page/page.graph\";"
                    .parse()
                    .expect("tokens");
                let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
                let mut c = graph_compiler::Source::tokens(ts)
                    .relative_to(Some(dir))
                    .lower()
                    .map_err(|d| d.message.clone())?;
                graph_codegen::generate(&mut c, graph_codegen::Tooling::With)
                    .map(|_| ())
                    .map_err(|d| d.message.clone())
            })
            .unwrap()
            .join();
        assert!(r.is_ok(), "the compile overflowed its stack");
        r.unwrap().expect("the page compiles");
    }
}

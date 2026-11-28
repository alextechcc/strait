//! The stores build without `std` (with `alloc`, and with neither): what a `no_std` crate
//! that runs a program needs. Each is `cargo check` of this crate with those features, in a
//! target directory of its own.

fn check(features: &[&str]) {
    let tmp = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let out = std::process::Command::new(env!("CARGO"))
        .args([
            "check",
            "--offline",
            "--quiet",
            "-p",
            "graph-std",
            "--no-default-features",
        ])
        .args(features)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("CARGO_TARGET_DIR", tmp.join("graph_std_no_std"))
        .env_remove("RUSTC_WRAPPER")
        .output()
        .expect("cargo runs");
    assert!(
        out.status.success(),
        "graph-std {features:?} does not build:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
mod slow {
    use super::*;

    #[test]
    #[ignore = "slow: the full tier"]
    fn builds_with_alloc_and_without_std() {
        check(&["--features", "alloc"]);
    }

    #[test]
    #[ignore = "slow: the full tier"]
    fn builds_with_neither() {
        check(&[]);
    }
}

#[test]
fn builds_with_exact_fractions_and_without_std() {
    check(&["--features", "rational"]);
    check(&["--features", "bigrational"]);
}

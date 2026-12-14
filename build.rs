//! @file build.rs
//! @brief Build script emitting the compiled Rust target triple for live auto-update.
//! @details Reads Cargo's `TARGET` environment variable and exports
//!          `EASTRON_TARGET_TRIPLE` via `cargo:rustc-env` so the running binary
//!          identifies its exact release bundle asset at runtime (DES-135).
//! @satisfies DES-135

fn main() {
    let target = std::env::var("TARGET").unwrap_or_else(|_| "unknown".to_owned());
    println!("cargo:rustc-env=EASTRON_TARGET_TRIPLE={target}");
    println!("cargo:rerun-if-env-changed=TARGET");
}

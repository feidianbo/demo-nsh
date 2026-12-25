//! Compiles the app's `locales/` into the JSON that `cargo run`'s root reads
//! (`src/main.rs`). `nsh run`, `nsh test` and `nsh package` read `locales/`
//! themselves and do not use it.

use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo::rerun-if-changed=locales");
    let manifest = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let locales = PathBuf::from(manifest).join("locales");
    // Read as rust-i18n reads them (and as nsh does): language, then key.
    let translations =
        rust_i18n_support::try_load_locales(&locales.to_string_lossy(), |_| false, true)
            .unwrap_or_else(|e| panic!("locales/: {e}"));
    let json = serde_json::to_string(&translations).expect("translations as JSON");
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("translations.json");
    fs::write(out, json).expect("write translations.json");
}

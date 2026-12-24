//! Embarque le tmux statique produit par `scripts/build-tmux.sh`, s'il existe pour cette architecture.

use std::path::Path;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(bundled_tmux)");
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let binary = Path::new(&root).join("../../dist/tmux").join(arch);
    println!("cargo::rerun-if-changed={}", binary.display());
    if binary.is_file() {
        println!("cargo::rustc-cfg=bundled_tmux");
        println!("cargo::rustc-env=BUNDLED_TMUX={}", binary.display());
    }
}

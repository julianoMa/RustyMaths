//! Convertit l'icône PNG (55 x 56) au format NWI de NumWorks.
use std::path::Path;
use std::process::Command;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.png");

    // Les tests sur ordinateur n'ont pas besoin de l'icône.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("none") {
        return;
    }

    let icon = Path::new(&env::var("OUT_DIR").unwrap()).join("icon.nwi");
    let npx = if cfg!(windows) { "npx.cmd" } else { "npx" };
    let status = Command::new(npx)
        .args(["--yes", "--", "nwlink@1.0.0", "png-nwi", "assets/icon.png"])
        .arg(&icon)
        .status()
        .expect("npx est introuvable : installez Node.js");
    assert!(status.success(), "la conversion de l'icône a échoué");
    assert!(fs::metadata(&icon).is_ok_and(|m| m.len() > 0), "icône vide");
}

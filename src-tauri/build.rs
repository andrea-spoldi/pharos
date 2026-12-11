//! Embeds the branded build's platform repo (T-013). `PHAROS_PLATFORM_CONFIG` names a
//! `platform.json`; it is validated with the engine's own rules (the same file, compiled here)
//! and an invalid one fails the build. Unset → `null`, an unbranded build.

#[allow(dead_code)]
#[path = "../crates/pharos-engine/src/bundled.rs"]
mod bundled;

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=PHAROS_PLATFORM_CONFIG");
    println!("cargo:rerun-if-changed=../crates/pharos-engine/src/bundled.rs");
    let out =
        PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("bundled_platform.json");
    let embedded = match std::env::var("PHAROS_PLATFORM_CONFIG") {
        Ok(path) if !path.is_empty() => {
            println!("cargo:rerun-if-changed={path}");
            let raw = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("PHAROS_PLATFORM_CONFIG {path}: {e}"));
            let platform = bundled::BundledPlatform::parse(&raw)
                .unwrap_or_else(|e| panic!("PHAROS_PLATFORM_CONFIG {path}: {e}"));
            serde_json::to_string(&platform).expect("serialise platform")
        }
        _ => "null".to_owned(),
    };
    std::fs::write(&out, embedded).expect("write bundled_platform.json");
    tauri_build::build()
}

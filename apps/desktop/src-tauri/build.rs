// Déclare les commandes dans le manifeste ACL (ADR 0014).
// `COMMANDS` vient du même fichier que l'application : `include!("src/command_list.rs")`.

include!("src/command_list.rs");

fn main() {
    let result = tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    );
    if let Err(error) = result {
        panic!("tauri-build: manifeste des commandes: {error}");
    }
    // Tauri n'embarque le manifeste que dans le binaire de l'application
    // (tauri-apps/tauri#13419). Sans Common Controls v6, le chargeur Windows
    // ne trouve pas `TaskDialogIndirect` et le test sort en 0xc0000139.
    embed_common_controls_v6_for_tests();
}

fn embed_common_controls_v6_for_tests() {
    let system = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let toolchain = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if system != "windows" || toolchain != "msvc" {
        return;
    }
    let manifest = manifest_path();
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!("cargo:rustc-link-arg-tests=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-tests=/MANIFESTINPUT:{}",
        manifest.display()
    );
}

fn manifest_path() -> std::path::PathBuf {
    let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") else {
        panic!("CARGO_MANIFEST_DIR est défini par Cargo");
    };
    std::path::PathBuf::from(dir).join("common-controls-v6.manifest.xml")
}

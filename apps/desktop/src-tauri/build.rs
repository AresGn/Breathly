//! Déclare les commandes dans le manifeste ACL (ADR 0014).
//!
//! `COMMANDS` vient du même fichier que l'application (`src/command_list.rs`).

#[path = "src/command_list.rs"]
mod command_list;

fn main() {
    let result = tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(command_list::COMMANDS)),
    );
    if let Err(error) = result {
        panic!("tauri-build: manifeste des commandes: {error}");
    }
}

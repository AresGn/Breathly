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
}

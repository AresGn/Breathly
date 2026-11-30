//! Application de bureau de Breathly (module `app-ui`, côté Rust).
//!
//! Elle ouvre la fenêtre et expose le cœur à l'interface par des commandes Tauri enregistrées une à une
//! (design 0002 §6). Elle ne contient aucune règle métier : celles-ci vivent dans `crates/`.

mod command_list;
mod commands;
mod error;
mod logging;
mod path_input;

pub use command_list::COMMANDS;
pub use error::AppError;
pub use path_input::{ExclusionPath, PATH_BEARING_COMMANDS};

/// Lance l'application et bloque jusqu'à la fermeture de la fenêtre.
///
/// # Errors
///
/// Renvoie l'erreur de Tauri si le contexte ou la fenêtre ne peuvent pas être créés.
pub fn run() -> tauri::Result<()> {
    // Un second init (tests) est ignoré dans `logging::init` : l'abonné n'existe qu'une fois.
    logging::init();
    tracing::info!(code = "desktop.start");

    tauri::Builder::default()
        // Les contrats ajoutent leurs commandes ici, en même temps que dans COMMANDS (TS-05).
        .invoke_handler(tauri::generate_handler![])
        .run(tauri::generate_context!())
}

//! Application de bureau de Breathly (module `app-ui`, côté Rust).
//!
//! Elle ouvre la fenêtre et expose le cœur à l'interface par des commandes Tauri enregistrées une à une
//! (design 0002 §6). Elle ne contient aucune règle métier : celles-ci vivent dans `crates/`.

mod cancel_task;
mod command_list;
mod error;
mod invoke_handler;
mod logging;
mod path_input;
mod tasks;

use cancel_task::cancel_task;

pub use command_list::COMMANDS;
pub use path_input::PATH_BEARING_COMMANDS;

/// Prépare le constructeur : registre de tâches et commandes enregistrées.
///
/// Les tests TS-05 passent par ici, comme [`run`].
#[must_use]
pub fn prepare<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .manage(tasks::TaskRegistry::new())
        .invoke_handler(breathly_invoke_handler!())
}

/// Lance l'application et bloque jusqu'à la fermeture de la fenêtre.
///
/// # Errors
///
/// Renvoie l'erreur de Tauri si le contexte ou la fenêtre ne peuvent pas être créés.
pub fn run() -> tauri::Result<()> {
    // Un second init (tests) est ignoré dans `logging::init` : l'abonné n'existe qu'une fois.
    logging::init();
    tracing::info!(code = "desktop.start");
    prepare(tauri::Builder::default()).run(tauri::generate_context!())
}

//! Application de bureau de Breathly (module `app-ui`, côté Rust).
//!
//! Elle ouvre la fenêtre et expose le cœur à l'interface par des commandes Tauri enregistrées une à une
//! (design 0002 §6). Elle ne contient aucune règle métier : celles-ci vivent dans `crates/`.

mod cancel_task;
mod clean_error;
mod cleanup;
mod command_list;
mod error;
mod invoke_handler;
mod logging;
mod path_input;
mod purge;
mod task_result;
mod tasks;

use cancel_task::cancel_task;
use cleanup::{start_cleanup, stop_cleanup};
use purge::{preview_purge_trash, purge_trash};
use task_result::get_task_result;

pub use cleanup::{CleanupPlaces, CleanupRuntime};
pub use purge::PurgeRuntime;

pub use command_list::COMMANDS;
pub use path_input::PATH_BEARING_COMMANDS;

/// Prépare le constructeur pour les tests : mêmes commandes que [`run`], corbeille et nettoyage fermés.
///
/// [`run`] branche la corbeille du système. Ici, rien n'est lu sur la vraie corbeille.
#[must_use]
pub fn prepare<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    // Corbeille fermée : les tests qui passent par ici ne lisent pas la vraie corbeille.
    prepare_with(builder, PurgeRuntime::closed(), CleanupRuntime::closed())
}

/// Comme [`prepare`], avec la corbeille, l'historique et les dossiers fournis (tests, lancement réel).
#[must_use]
pub fn prepare_with<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
    purge: PurgeRuntime,
    cleanup: CleanupRuntime,
) -> tauri::Builder<R> {
    builder
        .manage(tasks::TaskRegistry::new())
        .manage(purge)
        .manage(cleanup)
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
    prepare_with(
        tauri::Builder::default(),
        PurgeRuntime::system(),
        CleanupRuntime::system(),
    )
    .run(tauri::generate_context!())
}

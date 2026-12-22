//! Enregistrement unique des commandes Tauri.
//!
//! `run` et les tests TS-05 passent par [`breathly_invoke_handler`] : un seul endroit à tenir
//! aligné avec [`crate::COMMANDS`] et `capabilities/main.json`.

/// Développe le même `generate_handler!` que l'application (TS-05).
///
/// Les contrats ajoutent leurs fonctions ici, en même temps que dans `COMMANDS`.
#[macro_export]
macro_rules! breathly_invoke_handler {
    () => {
        ::tauri::generate_handler![
            cancel_task,
            get_task_result,
            preview_purge_trash,
            purge_trash,
            start_cleanup,
            stop_cleanup,
        ]
    };
}

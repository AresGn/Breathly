// Liste unique des commandes Tauri (ADR 0014, SEC3, TS-05).
//
// Commentaires `//` (pas `//!`) : ce fichier est inclus tel quel dans `build.rs` via
// `include!` (ADR 0014). Chaque ticket de contrat ajoute ici le nom en snake_case, la
// permission `allow-<nom-en-tirets>` dans `capabilities/main.json`, et la fonction dans
// `breathly_invoke_handler!`. Une PR qui n'ajoute que l'un des trois échoue au test.

/// Noms des commandes exposées à la fenêtre `main`.
///
/// `cancel_task` vient du registre de tâches (#36). Les contrats ajoutent les leurs.
pub const COMMANDS: &[&str] = &[
    "cancel_task",
    "get_task_result",
    "preview_purge_trash",
    "purge_trash",
    "start_cleanup",
    "stop_cleanup",
];

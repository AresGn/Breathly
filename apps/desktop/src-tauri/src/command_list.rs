//! Liste unique des commandes Tauri (ADR 0014, SEC3, TS-05).
//!
//! Chaque ticket de contrat ajoute ici le nom en `snake_case`, la permission
//! `allow-<nom-en-tirets>` dans `capabilities/main.json`, et la fonction dans
//! `generate_handler!`. Une PR qui n'ajoute que l'un des trois échoue au test.

/// Noms des commandes exposées à la fenêtre `main`.
///
/// Vide au socle (#34) : les contrats (#37, #61, #86, #113) remplissent la liste.
pub const COMMANDS: &[&str] = &[];

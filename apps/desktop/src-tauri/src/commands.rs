//! Fonctions des commandes Tauri.
//!
//! Au socle (#34) aucune commande métier n'est déclarée. Chaque contrat ajoute :
//! 1. le nom dans [`crate::COMMANDS`] ;
//! 2. la permission `allow-<nom-en-tirets>` dans `capabilities/main.json` ;
//! 3. la fonction ici et dans `generate_handler!` de `lib.rs`.
//!
//! Les commandes qui touchent au disque ou à la corbeille sont `#[tauri::command(async)]`
//! ou passent par le registre de tâches (ADR 0013).

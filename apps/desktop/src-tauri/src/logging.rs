//! Journaux `tracing` à liste blanche (SEC9).
//!
//! On n'émet que des identifiants et des codes. Jamais un chemin complet, le contenu d'un
//! fichier, un titre de fenêtre ou une URL. Le contrôle global de la sortie est le ticket TS-11
//! (#126).

use tracing_subscriber::fmt;

/// Démarre l'abonné `fmt` une seule fois.
///
/// Un second appel (rejeu de tests) échoue : l'abonné global n'existe qu'une fois, c'est attendu.
pub fn init() {
    // Échec = déjà initialisé ; on ne panique pas et on n'invente pas de repli.
    let _ = fmt().with_target(false).try_init();
}

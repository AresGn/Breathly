//! Entrées de commande qui portent un chemin.
//!
//! Une commande sans chemin prend des identifiants (`ItemId`, jeton, …). La seule commande
//! autorisée à recevoir un chemin est `set_settings` (liste d'exclusion, SEC3, ADR 0014) : elle
//! utilise [`ExclusionPath`], type rare et visible en relecture.

use serde::Deserialize;

/// Chemin d'exclusion reçu de l'interface. Visible en relecture : hors `set_settings`, interdit.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[allow(
    dead_code,
    reason = "socle #34 : utilisé par set_settings dès le ticket de contrat des réglages"
)]
pub(crate) struct ExclusionPath(String);

impl ExclusionPath {
    /// Texte du chemin tel que fourni par l'interface (à valider côté cœur, SEC5).
    #[must_use]
    #[allow(
        dead_code,
        reason = "socle #34 : utilisé par set_settings dès le ticket de contrat des réglages"
    )]
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// Commandes autorisées à porter [`ExclusionPath`] (TS-03). Toute autre commande : identifiants.
pub const PATH_BEARING_COMMANDS: &[&str] = &["set_settings"];

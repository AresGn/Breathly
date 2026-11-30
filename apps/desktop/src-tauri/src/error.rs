//! Erreur du contrat interface ↔ cœur : code stable, clé de traduction, paramètres.
//!
//! Aucun texte destiné à l'utilisateur (US-002.3, design 0002 §6). L'interface traduit
//! via `key` et `params`. DTO exposé à TypeScript via ts-rs (ADR 0016, ticket #35).

use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;

/// Erreur renvoyée par une commande Tauri.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
#[allow(
    dead_code,
    reason = "socle #34 : branché dès la première commande des tickets de contrat"
)]
pub(crate) struct AppError {
    /// Code stable (`desktop.not_implemented`, `clean.token_invalid`, …).
    pub code: String,
    /// Clé de catalogue (`errors.<code>`).
    pub key: String,
    /// Paramètres de formatage : identifiants et compteurs, jamais un chemin (SEC9).
    pub params: BTreeMap<String, String>,
}

impl AppError {
    /// Construit une erreur à partir d'un code stable ; la clé vaut `errors.<code>`.
    #[must_use]
    #[allow(
        dead_code,
        reason = "socle #34 : branché dès la première commande des tickets de contrat"
    )]
    pub(crate) fn from_code(code: &'static str, params: BTreeMap<String, String>) -> Self {
        Self {
            code: code.to_owned(),
            key: format!("errors.{code}"),
            params,
        }
    }

    /// Commande pas encore branchée (les contrats répondent ainsi tant que le cœur manque).
    #[must_use]
    #[allow(
        dead_code,
        reason = "socle #34 : branché dès la première commande des tickets de contrat"
    )]
    pub(crate) fn not_implemented(command: &'static str) -> Self {
        let mut params = BTreeMap::new();
        params.insert("command".to_owned(), command.to_owned());
        Self::from_code("desktop.not_implemented", params)
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.code)
    }
}

impl std::error::Error for AppError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_carries_code_key_and_params_without_user_text() {
        let error = AppError::not_implemented("get_settings");
        assert_eq!(error.code, "desktop.not_implemented");
        assert_eq!(error.key, "errors.desktop.not_implemented");
        assert_eq!(
            error.params.get("command").map(String::as_str),
            Some("get_settings")
        );
        let json = serde_json::to_string(&error).expect("serialize");
        assert!(!json.contains("pas encore"));
        assert!(!json.contains("not implemented"));
    }
}

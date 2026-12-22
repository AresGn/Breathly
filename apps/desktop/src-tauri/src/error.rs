//! Erreur du contrat interface ↔ cœur : code stable, clé de traduction, paramètres.
//!
//! Aucun texte destiné à l'utilisateur (US-002.3, design 0002 §6). L'interface traduit
//! via `key` et `params`. DTO exposé à TypeScript via ts-rs (ADR 0016, ticket #35).

use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;

/// Code stable d'erreur renvoyé par une commande Tauri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) enum ErrorCode {
    /// Commande enregistrée mais pas encore branchée sur le cœur.
    #[serde(rename = "desktop.not_implemented")]
    #[allow(
        dead_code,
        reason = "socle #34 : branché dès la première commande des tickets de contrat"
    )]
    DesktopNotImplemented,
    /// Une tâche de la même sorte est déjà en cours.
    #[serde(rename = "tasks.already_running")]
    TasksAlreadyRunning,
    /// Identifiant de tâche inconnu du registre.
    #[serde(rename = "tasks.unknown_id")]
    TasksUnknownId,
    /// La tâche n'est plus en cours d'exécution.
    #[serde(rename = "tasks.not_running")]
    TasksNotRunning,
    /// La tâche n'est pas encore terminée : elle n'a pas de résultat.
    #[serde(rename = "tasks.still_running")]
    TasksStillRunning,
    /// La tâche a paniqué sur son fil d'exécution.
    #[serde(rename = "tasks.panicked")]
    TasksPanicked,
    /// Impossible de créer le fil de la tâche ou du relais.
    #[serde(rename = "tasks.spawn_failed")]
    TasksSpawnFailed,
    /// Le compteur d'identifiants de tâches est épuisé.
    #[serde(rename = "tasks.id_exhausted")]
    TasksIdExhausted,
    /// Le canal du relais s'est fermé sans message terminal.
    #[serde(rename = "tasks.ended_without_terminal")]
    TasksEndedWithoutTerminal,
    /// Jeton de confirmation inconnu.
    #[serde(rename = "clean.token_invalid")]
    CleanTokenInvalid,
    /// Jeton de confirmation expiré.
    #[serde(rename = "clean.token_expired")]
    CleanTokenExpired,
    /// Jeton de confirmation déjà utilisé.
    #[serde(rename = "clean.token_used")]
    CleanTokenUsed,
    /// Aucun élément sélectionné.
    #[serde(rename = "clean.empty_selection")]
    CleanEmptySelection,
    /// Aléa indisponible pour émettre un jeton.
    #[serde(rename = "clean.entropy_unavailable")]
    CleanEntropyUnavailable,
    /// Horloge inutilisable.
    #[serde(rename = "clean.clock_range")]
    CleanClockRange,
    /// La sélection n'est pas celle de l'aperçu.
    #[serde(rename = "clean.purge_mismatch")]
    CleanPurgeMismatch,
    /// Corbeille inutilisable.
    #[serde(rename = "clean.trash_unavailable")]
    CleanTrashUnavailable,
    /// Élément de l'aperçu absent de la corbeille.
    #[serde(rename = "clean.trash_item_missing")]
    CleanTrashItemMissing,
    /// Historique non inscriptible : rien n'est purgé.
    #[serde(rename = "clean.history_unwritable")]
    CleanHistoryUnwritable,
}

impl ErrorCode {
    /// Représentation textuelle du code stable (journaux SEC9 et affichage).
    #[must_use]
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::DesktopNotImplemented => "desktop.not_implemented",
            Self::TasksAlreadyRunning => "tasks.already_running",
            Self::TasksUnknownId => "tasks.unknown_id",
            Self::TasksNotRunning => "tasks.not_running",
            Self::TasksStillRunning => "tasks.still_running",
            Self::TasksPanicked => "tasks.panicked",
            Self::TasksSpawnFailed => "tasks.spawn_failed",
            Self::TasksIdExhausted => "tasks.id_exhausted",
            Self::TasksEndedWithoutTerminal => "tasks.ended_without_terminal",
            Self::CleanTokenInvalid => "clean.token_invalid",
            Self::CleanTokenExpired => "clean.token_expired",
            Self::CleanTokenUsed => "clean.token_used",
            Self::CleanEmptySelection => "clean.empty_selection",
            Self::CleanEntropyUnavailable => "clean.entropy_unavailable",
            Self::CleanClockRange => "clean.clock_range",
            Self::CleanPurgeMismatch => "clean.purge_mismatch",
            Self::CleanTrashUnavailable => "clean.trash_unavailable",
            Self::CleanTrashItemMissing => "clean.trash_item_missing",
            Self::CleanHistoryUnwritable => "clean.history_unwritable",
        }
    }

    /// Clé de catalogue associée (`errors.<code>`).
    #[must_use]
    pub(crate) const fn key(self) -> ErrorKey {
        match self {
            Self::DesktopNotImplemented => ErrorKey::DesktopNotImplemented,
            Self::TasksAlreadyRunning => ErrorKey::TasksAlreadyRunning,
            Self::TasksUnknownId => ErrorKey::TasksUnknownId,
            Self::TasksNotRunning => ErrorKey::TasksNotRunning,
            Self::TasksStillRunning => ErrorKey::TasksStillRunning,
            Self::TasksPanicked => ErrorKey::TasksPanicked,
            Self::TasksSpawnFailed => ErrorKey::TasksSpawnFailed,
            Self::TasksIdExhausted => ErrorKey::TasksIdExhausted,
            Self::TasksEndedWithoutTerminal => ErrorKey::TasksEndedWithoutTerminal,
            Self::CleanTokenInvalid => ErrorKey::CleanTokenInvalid,
            Self::CleanTokenExpired => ErrorKey::CleanTokenExpired,
            Self::CleanTokenUsed => ErrorKey::CleanTokenUsed,
            Self::CleanEmptySelection => ErrorKey::CleanEmptySelection,
            Self::CleanEntropyUnavailable => ErrorKey::CleanEntropyUnavailable,
            Self::CleanClockRange => ErrorKey::CleanClockRange,
            Self::CleanPurgeMismatch => ErrorKey::CleanPurgeMismatch,
            Self::CleanTrashUnavailable => ErrorKey::CleanTrashUnavailable,
            Self::CleanTrashItemMissing => ErrorKey::CleanTrashItemMissing,
            Self::CleanHistoryUnwritable => ErrorKey::CleanHistoryUnwritable,
        }
    }
}

/// Clé de catalogue (`errors.<code>`) associée à un [`ErrorCode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) enum ErrorKey {
    /// Clé de traduction pour `desktop.not_implemented`.
    #[serde(rename = "errors.desktop.not_implemented")]
    #[allow(
        dead_code,
        reason = "socle #34 : branché dès la première commande des tickets de contrat"
    )]
    DesktopNotImplemented,
    /// Clé de traduction pour `tasks.already_running`.
    #[serde(rename = "errors.tasks.already_running")]
    TasksAlreadyRunning,
    /// Clé de traduction pour `tasks.unknown_id`.
    #[serde(rename = "errors.tasks.unknown_id")]
    TasksUnknownId,
    /// Clé de traduction pour `tasks.not_running`.
    #[serde(rename = "errors.tasks.not_running")]
    TasksNotRunning,
    /// Clé de traduction pour `tasks.still_running`.
    #[serde(rename = "errors.tasks.still_running")]
    TasksStillRunning,
    /// Clé de traduction pour `tasks.panicked`.
    #[serde(rename = "errors.tasks.panicked")]
    TasksPanicked,
    /// Clé de traduction pour `tasks.spawn_failed`.
    #[serde(rename = "errors.tasks.spawn_failed")]
    TasksSpawnFailed,
    /// Clé de traduction pour `tasks.id_exhausted`.
    #[serde(rename = "errors.tasks.id_exhausted")]
    TasksIdExhausted,
    /// Clé de traduction pour `tasks.ended_without_terminal`.
    #[serde(rename = "errors.tasks.ended_without_terminal")]
    TasksEndedWithoutTerminal,
    /// Clé de traduction pour `clean.token_invalid`.
    #[serde(rename = "errors.clean.token_invalid")]
    CleanTokenInvalid,
    /// Clé de traduction pour `clean.token_expired`.
    #[serde(rename = "errors.clean.token_expired")]
    CleanTokenExpired,
    /// Clé de traduction pour `clean.token_used`.
    #[serde(rename = "errors.clean.token_used")]
    CleanTokenUsed,
    /// Clé de traduction pour `clean.empty_selection`.
    #[serde(rename = "errors.clean.empty_selection")]
    CleanEmptySelection,
    /// Clé de traduction pour `clean.entropy_unavailable`.
    #[serde(rename = "errors.clean.entropy_unavailable")]
    CleanEntropyUnavailable,
    /// Clé de traduction pour `clean.clock_range`.
    #[serde(rename = "errors.clean.clock_range")]
    CleanClockRange,
    /// Clé de traduction pour `clean.purge_mismatch`.
    #[serde(rename = "errors.clean.purge_mismatch")]
    CleanPurgeMismatch,
    /// Clé de traduction pour `clean.trash_unavailable`.
    #[serde(rename = "errors.clean.trash_unavailable")]
    CleanTrashUnavailable,
    /// Clé de traduction pour `clean.trash_item_missing`.
    #[serde(rename = "errors.clean.trash_item_missing")]
    CleanTrashItemMissing,
    /// Clé de traduction pour `clean.history_unwritable`.
    #[serde(rename = "errors.clean.history_unwritable")]
    CleanHistoryUnwritable,
}

/// Erreur renvoyée par une commande Tauri.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) struct AppError {
    /// Code stable (`desktop.not_implemented`, `clean.token_invalid`, …).
    pub code: ErrorCode,
    /// Clé de catalogue (`errors.<code>`).
    pub key: ErrorKey,
    /// Paramètres de formatage : identifiants et compteurs, jamais un chemin (SEC9).
    pub params: BTreeMap<String, String>,
}

impl AppError {
    /// Construit une erreur à partir d'un code stable ; la clé vaut `errors.<code>`.
    #[must_use]
    pub(crate) const fn from_code(code: ErrorCode, params: BTreeMap<String, String>) -> Self {
        Self {
            code,
            key: code.key(),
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
        Self::from_code(ErrorCode::DesktopNotImplemented, params)
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code.as_str())
    }
}

impl std::error::Error for AppError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_carries_code_key_and_params_without_user_text() {
        let error = AppError::not_implemented("get_settings");
        assert_eq!(error.code, ErrorCode::DesktopNotImplemented);
        assert_eq!(error.key, ErrorKey::DesktopNotImplemented);
        assert_eq!(
            error.params.get("command").map(String::as_str),
            Some("get_settings")
        );
        let value = serde_json::to_value(&error).expect("serialize value");
        assert_eq!(value["code"], "desktop.not_implemented");
        assert_eq!(value["key"], format!("errors.{}", error.code.as_str()));
        let json = value.to_string();
        assert!(!json.contains("pas encore"));
        assert!(!json.contains("not implemented"));
    }
}

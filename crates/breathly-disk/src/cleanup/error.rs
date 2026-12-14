//! Échecs du nettoyage et de sa simulation : un code stable et une clé de traduction, jamais un chemin (SEC9).

use breathly_platform::PlatformError;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CleanError {
    #[error("jeton de confirmation invalide")]
    TokenInvalid,
    #[error("jeton de confirmation expiré")]
    TokenExpired,
    #[error("jeton de confirmation déjà utilisé")]
    TokenUsed,
    #[error("aucun élément sélectionné")]
    EmptySelection,
    #[error("aléa indisponible pour le jeton")]
    EntropyUnavailable,
    #[error("horloge inutilisable")]
    ClockRange,
    /// La sélection n'est pas celle figée par l'aperçu : rien n'est purgé.
    #[error("sélection différente de l'aperçu")]
    PurgeMismatch,
    #[error("corbeille inutilisable")]
    TrashUnavailable,
    /// Un élément de l'aperçu n'est plus dans la corbeille : rien n'est purgé.
    #[error("élément absent de la corbeille")]
    TrashItemMissing,
    /// L'historique n'a pas pu être écrit : aucune suppression (US-040.5, TS-06).
    #[error("historique non inscriptible")]
    HistoryUnwritable,
}

impl CleanError {
    /// Code stable, repris dans les journaux et par l'interface.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::TokenInvalid => "clean.token_invalid",
            Self::TokenExpired => "clean.token_expired",
            Self::TokenUsed => "clean.token_used",
            Self::EmptySelection => "clean.empty_selection",
            Self::EntropyUnavailable => "clean.entropy_unavailable",
            Self::ClockRange => "clean.clock_range",
            Self::PurgeMismatch => "clean.purge_mismatch",
            Self::TrashUnavailable => "clean.trash_unavailable",
            Self::TrashItemMissing => "clean.trash_item_missing",
            Self::HistoryUnwritable => "clean.history_unwritable",
        }
    }

    /// Clé du texte affiché, dans les catalogues de `locales/`.
    #[must_use]
    pub const fn translation_key(self) -> &'static str {
        match self {
            Self::TokenInvalid => "errors.clean.token_invalid",
            Self::TokenExpired => "errors.clean.token_expired",
            Self::TokenUsed => "errors.clean.token_used",
            Self::EmptySelection => "errors.clean.empty_selection",
            Self::EntropyUnavailable => "errors.clean.entropy_unavailable",
            Self::ClockRange => "errors.clean.clock_range",
            Self::PurgeMismatch => "errors.clean.purge_mismatch",
            Self::TrashUnavailable => "errors.clean.trash_unavailable",
            Self::TrashItemMissing => "errors.clean.trash_item_missing",
            Self::HistoryUnwritable => "errors.clean.history_unwritable",
        }
    }

    /// Une erreur de corbeille, sans chemin (SEC9).
    #[must_use]
    pub(crate) fn from_trash(error: &PlatformError) -> Self {
        match error {
            PlatformError::TrashItemNotFound { .. } => Self::TrashItemMissing,
            PlatformError::TrashUnavailable
            | PlatformError::TrashSourceMissing
            | PlatformError::RestoreCollision { .. }
            | PlatformError::MeasureUnavailable { .. }
            | PlatformError::StandardPathUnavailable { .. }
            | PlatformError::TempDirUnsafe
            | PlatformError::PathUnresolvable
            | PlatformError::EntropyUnavailable
            | PlatformError::PrivateFileUnwritable => Self::TrashUnavailable,
        }
    }
}

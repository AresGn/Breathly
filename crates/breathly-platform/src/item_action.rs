//! Ports d'action sur un élément ancré : corbeille ou suppression définitive (ADR 0005, ADR 0018).
//!
//! Une action reçoit une [`PathAnchor`], jamais un chemin : elle s'appuie sur l'identité de l'élément.

use thiserror::Error;

use crate::safe_path::PathAnchor;
use crate::trash::TrashItemId;
use crate::units::ByteSize;

/// Pourquoi l'action n'a pas abouti. Aucune variante ne porte de chemin (SEC9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ActionError {
    /// L'action traverserait un autre volume : l'élément est laissé en place (ADR 0018).
    #[error("l'élément est sur un autre volume")]
    CrossVolume,
    /// La corbeille refuse : l'élément n'est jamais supprimé définitivement à la place (invariant 2).
    #[error("la corbeille a refusé l'élément")]
    TrashRefused,
    /// La corbeille n'a pas confirmé l'envoi : l'élément n'est plus à sa place et sa référence est inconnue.
    #[error("la corbeille n'a pas confirmé l'envoi")]
    TrashUnconfirmed,
    /// La corbeille a refusé l'élément et il n'a pas pu revenir à sa place : il est intact dans la quarantaine.
    #[error("l'élément est resté dans la quarantaine")]
    LeftInQuarantine,
    /// Une suppression définitive s'est interrompue dans un dossier : `freed` octets sont perdus, le reste est en
    /// place. `freed` vaut 0 si seuls des éléments vides ont disparu.
    #[error("l'élément n'a été supprimé qu'en partie")]
    Partial { freed: ByteSize },
    /// L'élément est resté entier.
    #[error("l'action a échoué")]
    Failed,
}

impl ActionError {
    /// Code stable, repris dans l'historique et les journaux.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::CrossVolume => "platform.action_cross_volume",
            Self::TrashRefused => "platform.action_trash_refused",
            Self::TrashUnconfirmed => "platform.action_trash_unconfirmed",
            Self::LeftInQuarantine => "platform.action_left_in_quarantine",
            Self::Partial { .. } => "platform.action_partial",
            Self::Failed => "platform.action_failed",
        }
    }

    /// Clé du texte affiché, dans les catalogues de `locales/`.
    #[must_use]
    pub const fn translation_key(self) -> &'static str {
        match self {
            Self::CrossVolume => "errors.platform.action_cross_volume",
            Self::TrashRefused => "errors.platform.action_trash_refused",
            Self::TrashUnconfirmed => "errors.platform.action_trash_unconfirmed",
            Self::LeftInQuarantine => "errors.platform.action_left_in_quarantine",
            Self::Partial { .. } => "errors.platform.action_partial",
            Self::Failed => "errors.platform.action_failed",
        }
    }
}

/// Envoie un élément à la corbeille.
pub trait ItemTrasher: Send + Sync {
    /// Renvoie la référence qui permettra de le restaurer.
    ///
    /// # Errors
    /// [`ActionError`] : l'élément reste à sa place, sauf pour [`ActionError::TrashUnconfirmed`] et
    /// [`ActionError::LeftInQuarantine`]. Il n'est jamais supprimé définitivement (invariant 2).
    fn trash(&self, item: &PathAnchor) -> Result<TrashItemId, ActionError>;
}

/// Supprime un élément définitivement.
pub trait ItemDeleter: Send + Sync {
    /// Ne suit aucun lien.
    ///
    /// # Errors
    /// [`ActionError::Partial`] dès qu'une partie de l'élément a disparu. Toute autre erreur garantit que rien n'a
    /// été supprimé.
    fn delete(&self, item: &PathAnchor) -> Result<(), ActionError>;
}

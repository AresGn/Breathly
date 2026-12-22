//! Port de l'historique vu par l'exécuteur : une entrée `pending` avant chaque action, puis son résultat (SEC4,
//! design 0001 §3 et §4). L'écriture du fichier est un adapter, branché à part.

use std::fmt;
use std::path::Path;

use breathly_platform::{ByteSize, TrashItemId};
use breathly_rules::RuleId;

use super::destination::Destination;
use super::error::CleanError;

/// Référence d'une entrée ouverte, propre à l'historique qui l'a émise. Son `Debug` masque la valeur : elle peut
/// contenir un chemin (SEC9).
#[derive(Clone, PartialEq, Eq)]
pub struct EntryRef(String);

impl EntryRef {
    #[must_use]
    pub const fn new(raw: String) -> Self {
        Self(raw)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for EntryRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("EntryRef(..)")
    }
}

/// Ce que l'historique inscrit avant d'agir. Le chemin est celui d'origine (ADR 0018).
#[derive(Clone, Copy)]
pub struct PendingEntry<'a> {
    pub rule: &'a RuleId,
    pub path: &'a Path,
    /// `None` si l'élément est refusé avant d'être mesuré : on n'écrit pas 0 comme s'il était vide.
    pub size: Option<ByteSize>,
    /// `None` pour un élément 🔴, qui n'a aucune destination.
    pub destination: Option<Destination>,
}

/// Résultat d'une entrée (design 0001 §3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryOutcome {
    Trashed(TrashItemId),
    Permanent,
    /// Suppression définitive interrompue : `freed` octets sont perdus, le reste est en place.
    Partial {
        freed: ByteSize,
    },
    Skipped,
    Failed,
    /// L'élément n'est plus à sa place, et Breathly ne sait pas le restaurer.
    Uncertain,
}

pub trait CleanupJournal {
    /// Inscrit l'entrée `pending`. Tant qu'elle n'est pas écrite, l'appelant ne touche à rien (US-040.5).
    ///
    /// # Errors
    /// [`CleanError`] si l'entrée n'a pas pu être écrite.
    fn open_entry(&self, entry: &PendingEntry<'_>) -> Result<EntryRef, CleanError>;

    /// Inscrit le résultat. Un échec laisse l'entrée `pending` : elle sera vérifiée au démarrage suivant (ADR 0003).
    ///
    /// # Errors
    /// [`CleanError`] si le résultat n'a pas pu être écrit.
    fn close_entry(&self, entry: &EntryRef, outcome: &EntryOutcome) -> Result<(), CleanError>;
}

//! Historique du vidage : une entrée `pending` avant l'action, puis son résultat (ADR 0003, US-040.5).

use std::path::PathBuf;
use std::time::SystemTime;

use super::error::CleanError;
use super::history_file::HistoryFile;
use super::history_format::{HistoryNote, HistoryOutcome, pending_line, settle};
use super::history_time::rfc3339_utc;

/// L'historique vu par le vidage de la corbeille.
pub struct PurgeHistory {
    file: HistoryFile,
}

/// Lignes `pending` à faire passer à leur résultat.
pub(super) struct PendingPurge {
    lines: Vec<String>,
}

impl PurgeHistory {
    #[must_use]
    pub const fn new(path: PathBuf) -> Self {
        Self {
            file: HistoryFile::new(path),
        }
    }

    /// Écrit une entrée `pending` par élément. L'échec interdit le vidage (TS-06).
    ///
    /// # Errors
    /// `HistoryUnwritable` si le fichier ne peut pas recevoir les lignes, `ClockRange` si l'heure
    /// n'est pas convertible, `EntropyUnavailable` si l'identifiant ne peut pas être tiré.
    pub(super) fn record_pending(
        &self,
        notes: &[HistoryNote],
        now: SystemTime,
    ) -> Result<PendingPurge, CleanError> {
        let stamp = rfc3339_utc(now)?;
        let lines = notes
            .iter()
            .map(|note| pending_line(&stamp, note))
            .collect::<Result<Vec<_>, _>>()?;
        self.file.append(&lines)?;
        Ok(PendingPurge { lines })
    }

    /// Remplace les entrées `pending` par leur résultat. L'échec les laisse `pending` (ADR 0003).
    ///
    /// # Errors
    /// `HistoryUnwritable` si le fichier ne peut pas être réécrit.
    pub(super) fn record_outcome(
        &self,
        pending: &PendingPurge,
        outcome: HistoryOutcome,
    ) -> Result<(), CleanError> {
        let replacements = pending
            .lines
            .iter()
            .map(|line| settle(line, outcome))
            .collect::<Result<Vec<_>, _>>()?;
        self.file.replace(&replacements)
    }
}

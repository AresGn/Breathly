//! Historique du nettoyage : l'adapter de [`CleanupJournal`] sur le fichier de l'ADR 0003.

use std::path::PathBuf;
use std::sync::Arc;

use breathly_platform::Clock;

use super::error::CleanError;
use super::history_file::HistoryFile;
use super::history_format::{
    HistoryAction, HistoryNote, HistoryOutcome, pending_line, settle, settle_partial,
    settle_trashed,
};
use super::history_time::rfc3339_utc;
use super::journal::{CleanupJournal, EntryOutcome, EntryRef, PendingEntry};

/// L'historique vu par le nettoyage. La référence d'une entrée est sa ligne `pending`, propre à cette entrée.
pub struct CleanupHistory {
    file: HistoryFile,
    clock: Arc<dyn Clock>,
}

impl CleanupHistory {
    #[must_use]
    pub fn new(path: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self {
            file: HistoryFile::new(path),
            clock,
        }
    }
}

impl CleanupJournal for CleanupHistory {
    fn open_entry(&self, entry: &PendingEntry<'_>) -> Result<EntryRef, CleanError> {
        let stamp = rfc3339_utc(self.clock.now())?;
        let line = pending_line(
            &stamp,
            &HistoryNote {
                action: HistoryAction::Clean,
                rule: entry.rule.as_str().to_owned(),
                path: entry.path.to_string_lossy().into_owned(),
                size: entry.size,
                destination: entry.destination,
                trash_ref: None,
            },
        )?;
        self.file.append(std::slice::from_ref(&line))?;
        Ok(EntryRef::new(line))
    }

    fn close_entry(&self, entry: &EntryRef, outcome: &EntryOutcome) -> Result<(), CleanError> {
        let pending = entry.as_str();
        let replacement = match outcome {
            EntryOutcome::Trashed(id) => settle_trashed(pending, id.as_str()),
            EntryOutcome::Permanent => settle(pending, HistoryOutcome::Ok),
            EntryOutcome::Partial { freed } => settle_partial(pending, *freed),
            EntryOutcome::Skipped => settle(pending, HistoryOutcome::Skipped),
            EntryOutcome::Failed => settle(pending, HistoryOutcome::Error),
            EntryOutcome::Uncertain => settle(pending, HistoryOutcome::Uncertain),
        }?;
        self.file.replace(&[replacement])
    }
}

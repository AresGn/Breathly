//! Historique du vidage : une entrée `pending` avant l'action, puis son résultat (ADR 0003, US-040.5).
//!
//! Le fichier reste local. Un chemin n'est jamais mis dans une erreur ni dans un journal (SEC9).
//! Les fichiers sont créés aux droits du compte courant (SEC5).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use breathly_platform::{append_private, write_private};

use super::error::CleanError;
use super::history_format::{
    HistoryOutcome, PendingPurge, PurgeNote, pending_line, rewrite, rfc3339_utc,
};

const MAX_HISTORY_BYTES: u64 = 1_048_576;

/// Fichier JSON Lines du vidage (ADR 0003).
pub struct PurgeHistory {
    path: PathBuf,
    gate: Mutex<()>,
}

impl PurgeHistory {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            gate: Mutex::new(()),
        }
    }

    /// Écrit une entrée `pending` par élément. L'échec interdit le vidage (TS-06).
    ///
    /// # Errors
    /// `HistoryUnwritable` si le fichier ne peut pas recevoir les lignes, `ClockRange` si l'heure
    /// n'est pas convertible, `EntropyUnavailable` si l'identifiant ne peut pas être tiré.
    pub(super) fn record_pending(
        &self,
        notes: &[PurgeNote],
        now: SystemTime,
    ) -> Result<PendingPurge, CleanError> {
        let _guard = self.lock();
        let stamp = rfc3339_utc(now)?;
        let mut lines = Vec::with_capacity(notes.len());
        let mut text = String::new();
        for note in notes {
            let line = pending_line(&stamp, note)?;
            text.push_str(&line);
            text.push('\n');
            lines.push(line);
        }
        self.append(&text)?;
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
        let _guard = self.lock();
        let current = fs::read_to_string(&self.path).map_err(|_| CleanError::HistoryUnwritable)?;
        let updated = rewrite(&current, pending, outcome)?;
        let temp = self.temp_path();
        write_private(&temp, updated.as_bytes()).map_err(|_| CleanError::HistoryUnwritable)?;
        persist(&temp, &self.path)
    }

    fn append(&self, text: &str) -> Result<(), CleanError> {
        let extra = u64::try_from(text.len()).map_err(|_| CleanError::HistoryUnwritable)?;
        if file_len(&self.path)?.saturating_add(extra) > MAX_HISTORY_BYTES {
            return Err(CleanError::HistoryUnwritable);
        }
        append_private(&self.path, text.as_bytes()).map_err(|_| CleanError::HistoryUnwritable)
    }

    fn temp_path(&self) -> PathBuf {
        let name = self.path.file_name().map_or("history.jsonl", |name| {
            // file_name() ne contient pas de séparateur : le temporaire reste à côté du fichier.
            name.to_str().unwrap_or("history.jsonl")
        });
        let mut temp_name = String::from(name);
        temp_name.push_str(".tmp");
        self.path.with_file_name(temp_name)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn file_len(path: &Path) -> Result<u64, CleanError> {
    match fs::metadata(path) {
        Ok(meta) => Ok(meta.len()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(_) => Err(CleanError::HistoryUnwritable),
    }
}

fn persist(temp: &Path, dest: &Path) -> Result<(), CleanError> {
    if fs::rename(temp, dest).is_ok() {
        return Ok(());
    }
    if fs::remove_file(dest).is_err() {
        // Le temporaire ne doit pas rester si on abandonne.
        let _ = fs::remove_file(temp);
        return Err(CleanError::HistoryUnwritable);
    }
    if fs::rename(temp, dest).is_ok() {
        return Ok(());
    }
    let bytes = fs::read(temp).map_err(|_| CleanError::HistoryUnwritable)?;
    let wrote = write_private(dest, &bytes);
    // Le temporaire a été recopié ou l'écriture a échoué : il ne doit plus rester.
    let _ = fs::remove_file(temp);
    wrote.map_err(|_| CleanError::HistoryUnwritable)
}

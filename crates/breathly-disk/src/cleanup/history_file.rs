//! Le fichier de l'historique : ajout, puis remplacement des lignes `pending` (ADR 0003, SEC5).
//!
//! Le fichier reste local. Un chemin n'est jamais mis dans une erreur ni dans un journal (SEC9). Chaque écriture se
//! fait sous un verrou de fichier : le nettoyage, le vidage et une seconde fenêtre ne s'écrasent pas.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use breathly_platform::{append_private, write_private};

use super::error::CleanError;
use super::history_format::{Replacement, rewrite};

const MAX_HISTORY_BYTES: u64 = 1_048_576;

pub(super) struct HistoryFile {
    path: PathBuf,
}

impl HistoryFile {
    pub(super) const fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Ajoute les lignes et les synchronise sur le disque.
    pub(super) fn append(&self, lines: &[String]) -> Result<(), CleanError> {
        let _lock = self.lock()?;
        let mut text = String::new();
        for line in lines {
            text.push_str(line);
            text.push('\n');
        }
        let extra = u64::try_from(text.len()).map_err(|_| CleanError::HistoryUnwritable)?;
        if file_len(&self.path)?.saturating_add(extra) > MAX_HISTORY_BYTES {
            return Err(CleanError::HistoryUnwritable);
        }
        append_private(&self.path, text.as_bytes()).map_err(|_| CleanError::HistoryUnwritable)
    }

    /// Remplace des lignes `pending` par leur résultat. L'échec les laisse `pending` (ADR 0003).
    pub(super) fn replace(&self, replacements: &[Replacement]) -> Result<(), CleanError> {
        let _lock = self.lock()?;
        let current = fs::read_to_string(&self.path).map_err(|_| CleanError::HistoryUnwritable)?;
        let updated = rewrite(&current, replacements)?;
        let temp = self.beside(".tmp");
        write_private(&temp, updated.as_bytes()).map_err(|_| CleanError::HistoryUnwritable)?;
        persist(&temp, &self.path)
    }

    /// Le verrou est rendu quand le fichier renvoyé est fermé. Il porte sur un fichier voisin, car l'historique
    /// lui-même est remplacé par renommage.
    fn lock(&self) -> Result<File, CleanError> {
        let path = self.beside(".lock");
        append_private(&path, b"").map_err(|_| CleanError::HistoryUnwritable)?;
        let file = File::open(&path).map_err(|_| CleanError::HistoryUnwritable)?;
        file.lock().map_err(|_| CleanError::HistoryUnwritable)?;
        Ok(file)
    }

    fn beside(&self, suffix: &str) -> PathBuf {
        let mut name = self.path.clone().into_os_string();
        name.push(suffix);
        PathBuf::from(name)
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

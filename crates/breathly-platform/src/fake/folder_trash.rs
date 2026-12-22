use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use crate::error::PlatformError;
use crate::trash::{TrashItem, TrashItemId, TrashProvider};

/// Réponse du faux à un envoi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrashMood {
    #[default]
    Accepts,
    /// Refuse sans toucher à l'élément.
    Refuses,
    /// Prend l'élément puis échoue : l'envoi n'est pas confirmé.
    TakesWithoutConfirming,
}

#[derive(Default)]
struct State {
    items: BTreeMap<TrashItemId, TrashItem>,
    mood: TrashMood,
    next_id: u64,
}

/// Corbeille dans un dossier temporaire du test : les fichiers y sont vraiment déplacés, ce que [`super::MemoryTrash`]
/// ne fait pas. La vraie corbeille n'est jamais touchée.
pub struct FolderTrash {
    folder: PathBuf,
    state: Mutex<State>,
}

impl FolderTrash {
    /// `folder` doit exister, sur le même volume que les éléments.
    #[must_use]
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            state: Mutex::new(State::default()),
        }
    }

    pub fn set_mood(&self, mood: TrashMood) {
        self.lock().mood = mood;
    }

    /// Où se trouve le contenu d'un élément de la corbeille.
    #[must_use]
    pub fn content(&self, id: &TrashItemId) -> PathBuf {
        self.folder.join(id.as_str())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Un identifiant inconnu : rien n'est fait pour les autres.
fn check_known(state: &State, items: &[TrashItemId]) -> Result<(), PlatformError> {
    match items.iter().find(|id| !state.items.contains_key(*id)) {
        Some(missing) => Err(PlatformError::TrashItemNotFound {
            item: missing.clone(),
        }),
        None => Ok(()),
    }
}

impl TrashProvider for FolderTrash {
    fn send(&self, path: &Path) -> Result<TrashItemId, PlatformError> {
        let mut state = self.lock();
        if state.mood == TrashMood::Refuses {
            return Err(PlatformError::TrashUnavailable);
        }
        state.next_id += 1;
        let id = TrashItemId::new(format!("t-{}", state.next_id));
        let size = crate::safe_path::unfollowed_byte_size(path).ok();
        fs::rename(path, self.content(&id)).map_err(|_| PlatformError::TrashSourceMissing)?;
        if state.mood == TrashMood::TakesWithoutConfirming {
            return Err(PlatformError::TrashUnavailable);
        }
        let item = TrashItem {
            id: id.clone(),
            original_path: path.to_path_buf(),
            size,
            deleted_at: SystemTime::UNIX_EPOCH,
        };
        state.items.insert(id.clone(), item);
        Ok(id)
    }

    fn list(&self) -> Result<Vec<TrashItem>, PlatformError> {
        Ok(self.lock().items.values().cloned().collect())
    }

    fn restore(&self, items: &[TrashItemId]) -> Result<(), PlatformError> {
        let mut state = self.lock();
        check_known(&state, items)?;
        for id in items {
            let origin = state.items[id].original_path.clone();
            if origin.symlink_metadata().is_ok() {
                return Err(PlatformError::RestoreCollision { item: id.clone() });
            }
            fs::rename(self.content(id), origin).map_err(|_| PlatformError::TrashUnavailable)?;
            state.items.remove(id);
        }
        Ok(())
    }

    fn purge(&self, items: &[TrashItemId]) -> Result<(), PlatformError> {
        let mut state = self.lock();
        check_known(&state, items)?;
        for id in items {
            let content = self.content(id);
            let removed = if content.is_dir() {
                fs::remove_dir_all(content)
            } else {
                fs::remove_file(content)
            };
            removed.map_err(|_| PlatformError::TrashUnavailable)?;
            state.items.remove(id);
        }
        Ok(())
    }
}

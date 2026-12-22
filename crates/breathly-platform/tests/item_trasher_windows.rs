//! Windows : pendant l'envoi à la corbeille, aucun dossier de la chaîne ne peut être déplacé (ADR 0018).
#![cfg(windows)]

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use breathly_platform::{
    CanonicalPath, ItemTrasher, PathAnchor, PlatformError, SystemItemTrasher, TrashItem,
    TrashItemId, TrashProvider,
};

/// Tente de remplacer le dossier parent au pire moment, puis retient le résultat.
struct Swapper {
    parent: PathBuf,
    moved: Mutex<Option<bool>>,
}

impl TrashProvider for Swapper {
    fn send(&self, _path: &Path) -> Result<TrashItemId, PlatformError> {
        let swap = fs::rename(&self.parent, self.parent.with_extension("moved"));
        *self.moved.lock().unwrap_or_else(PoisonError::into_inner) = Some(swap.is_ok());
        Ok(TrashItemId::new("t-1".to_owned()))
    }

    fn list(&self) -> Result<Vec<TrashItem>, PlatformError> {
        Err(PlatformError::TrashUnavailable)
    }

    fn restore(&self, _items: &[TrashItemId]) -> Result<(), PlatformError> {
        Err(PlatformError::TrashUnavailable)
    }

    fn purge(&self, _items: &[TrashItemId]) -> Result<(), PlatformError> {
        Err(PlatformError::TrashUnavailable)
    }
}

#[test]
fn a_folder_of_the_chain_cannot_be_moved_during_the_send() -> Result<(), Box<dyn Error>> {
    let sandbox = tempfile::tempdir()?;
    let parent = sandbox.path().join("cache").join("inner");
    fs::create_dir_all(&parent)?;
    fs::write(parent.join("a.bin"), "a")?;
    let root = CanonicalPath::resolve(&sandbox.path().join("cache"))?;
    let anchor = PathAnchor::open(&root, &CanonicalPath::resolve(&parent.join("a.bin"))?)?;
    let swapper = Arc::new(Swapper {
        parent,
        moved: Mutex::new(None),
    });
    SystemItemTrasher::new(swapper.clone(), sandbox.path()).trash(&anchor)?;
    let moved = *swapper.moved.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(moved, Some(false));
    Ok(())
}

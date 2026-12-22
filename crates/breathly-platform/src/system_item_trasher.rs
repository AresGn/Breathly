//! Adapter réel de [`ItemTrasher`] : l'élément ancré atteint la corbeille sans qu'un chemin revérifié ne soit suivi
//! (ADR 0018). Linux : quarantaine privée du même volume. Windows : dossiers de la chaîne verrouillés.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as os;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::item_action::{ActionError, ItemTrasher};
use crate::safe_path::PathAnchor;
use crate::trash::{TrashItemId, TrashProvider};

const QUARANTINE: &str = "quarantine";

/// Envoie à la corbeille du système les éléments ancrés.
pub struct SystemItemTrasher {
    trash: Arc<dyn TrashProvider>,
    quarantine: PathBuf,
}

impl SystemItemTrasher {
    /// `state_dir` est le dossier d'état de Breathly (ADR 0003) : la quarantaine de Linux y est créée au besoin.
    #[must_use]
    pub fn new(trash: Arc<dyn TrashProvider>, state_dir: &Path) -> Self {
        Self {
            trash,
            quarantine: state_dir.join(QUARANTINE),
        }
    }
}

impl ItemTrasher for SystemItemTrasher {
    fn trash(&self, item: &PathAnchor) -> Result<TrashItemId, ActionError> {
        os::send(item, self.trash.as_ref(), &self.quarantine)
    }
}

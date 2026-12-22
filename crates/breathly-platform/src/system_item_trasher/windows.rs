//! Windows : la corbeille reçoit le chemin pendant que les dossiers de la chaîne sont tenus ouverts sans partage de
//! suppression : aucun ne peut être remplacé par une jonction (ADR 0018, note du 2026-10-19). Aucune quarantaine.

use std::path::Path;

use crate::item_action::ActionError;
use crate::safe_path::{PathAnchor, without_verbatim_prefix};
use crate::trash::{TrashItemId, TrashProvider};

pub(super) fn send(
    item: &PathAnchor,
    trash: &dyn TrashProvider,
    _quarantine: &Path,
) -> Result<TrashItemId, ActionError> {
    let path = item.held().locked_path();
    trash.send(&without_verbatim_prefix(path)).map_err(|_| {
        // La cause peut nommer un chemin : elle s'arrête ici (SEC9).
        if path.symlink_metadata().is_ok() {
            ActionError::TrashRefused
        } else {
            ActionError::TrashUnconfirmed
        }
    })
}

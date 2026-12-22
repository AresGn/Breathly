//! Adapter réel de [`ItemDeleter`] : suppression définitive relative à l'ancre (ADR 0018, ticket #82).

use crate::item_action::{ActionError, ItemDeleter};
use crate::safe_path::PathAnchor;

/// Supprime sans passer par la corbeille et sans suivre de lien. Réservé aux caches 🟢 (invariant 2).
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemItemDeleter;

impl ItemDeleter for SystemItemDeleter {
    fn delete(&self, item: &PathAnchor) -> Result<(), ActionError> {
        item.held().delete()
    }
}

//! Un élément vérifié, trié par la seule action que son niveau de risque permet (invariant 2, ADR 0005).
//!
//! Un cache 🟢 et un élément 🟡 sont deux types : la suppression définitive d'un élément 🟡 ne compile pas.

use std::path::Path;

use breathly_platform::{
    ActionError, ByteSize, ItemDeleter, ItemTrasher, MeasureError, TrashItemId,
};

use super::destination::Destination;
use crate::VerifiedItem;

/// Un cache 🟢 : le seul type qui se supprime définitivement.
///
/// ```
/// use breathly_disk::CacheItem;
/// use breathly_platform::{ActionError, ItemDeleter};
///
/// fn erase(item: &CacheItem, deleter: &dyn ItemDeleter) -> Result<(), ActionError> {
///     item.delete(deleter)
/// }
/// ```
pub struct CacheItem(VerifiedItem);

/// Un élément 🟡, à vérifier par l'utilisateur : il ne va qu'à la corbeille.
///
/// ```compile_fail,E0599
/// use breathly_disk::ReviewItem;
/// use breathly_platform::{ActionError, ItemDeleter};
///
/// fn erase(item: &ReviewItem, deleter: &dyn ItemDeleter) -> Result<(), ActionError> {
///     item.delete(deleter)
/// }
/// ```
pub struct ReviewItem(VerifiedItem);

impl CacheItem {
    /// # Errors
    /// Celles de [`ItemDeleter::delete`].
    pub fn delete(&self, deleter: &dyn ItemDeleter) -> Result<(), ActionError> {
        deleter.delete(self.0.anchor())
    }
}

impl ReviewItem {
    /// # Errors
    /// Celles de [`ItemTrasher::trash`].
    pub fn trash(&self, trasher: &dyn ItemTrasher) -> Result<TrashItemId, ActionError> {
        trasher.trash(self.0.anchor())
    }
}

pub(super) enum Actionable {
    Cache(CacheItem),
    Review(ReviewItem),
}

impl Actionable {
    /// `None` pour un élément 🔴 : aucune action n'existe pour lui (invariant 4).
    pub(super) fn sort(item: VerifiedItem) -> Option<Self> {
        match Destination::of(item.risk())? {
            Destination::Permanent => Some(Self::Cache(CacheItem(item))),
            Destination::Trash => Some(Self::Review(ReviewItem(item))),
        }
    }

    pub(super) const fn destination(&self) -> Destination {
        match self {
            Self::Cache(_) => Destination::Permanent,
            Self::Review(_) => Destination::Trash,
        }
    }

    pub(super) fn origin(&self) -> &Path {
        self.verified().origin()
    }

    pub(super) fn byte_size(&self) -> Result<ByteSize, MeasureError> {
        self.verified().anchor().byte_size()
    }

    pub(super) const fn verified(&self) -> &VerifiedItem {
        match self {
            Self::Cache(CacheItem(item)) | Self::Review(ReviewItem(item)) => item,
        }
    }
}

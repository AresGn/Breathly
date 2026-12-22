//! Ce qu'une suppression a déjà retiré : une erreur dit alors si l'élément est entier ou perdu en partie.

use std::io;

use crate::item_action::ActionError;
use crate::units::ByteSize;

#[derive(Default)]
pub(super) struct Removed {
    has_removed: bool,
    bytes: u64,
}

impl Removed {
    /// Un fichier ou un lien vient de disparaître (sa taille), ou un dossier vide (0).
    pub(super) const fn count(&mut self, bytes: u64) {
        self.has_removed = true;
        self.bytes = self.bytes.saturating_add(bytes);
    }

    pub(super) fn interrupted_by(&self, error: &io::Error) -> ActionError {
        if self.has_removed {
            return ActionError::Partial {
                freed: ByteSize::from_bytes(self.bytes),
            };
        }
        if error.kind() == io::ErrorKind::CrossesDevices {
            ActionError::CrossVolume
        } else {
            ActionError::Failed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_before_any_removal_leaves_the_item_whole() {
        let removed = Removed::default();
        let volume = io::ErrorKind::CrossesDevices.into();
        let denied = io::ErrorKind::PermissionDenied.into();
        assert_eq!(removed.interrupted_by(&volume), ActionError::CrossVolume);
        assert_eq!(removed.interrupted_by(&denied), ActionError::Failed);
    }

    #[test]
    fn any_removal_makes_the_loss_partial_even_without_a_byte() {
        let mut removed = Removed::default();
        let volume = io::ErrorKind::CrossesDevices.into();
        for (bytes, total) in [(0, 0), (4, 4), (3, 7)] {
            removed.count(bytes);
            let freed = ByteSize::from_bytes(total);
            assert_eq!(
                removed.interrupted_by(&volume),
                ActionError::Partial { freed }
            );
        }
    }
}

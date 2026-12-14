//! Élément « corbeille » de l'analyse du disque (US-037.1, ADR 0005).
//!
//! `start_disk_analysis` (ticket #62) inclut ce constat : taille lue par `TrashProvider`, niveau 🟡,
//! jamais sélectionné par défaut. Le vidage suit son propre aperçu, pas la simulation des fichiers.

use breathly_platform::{ByteSize, PlatformError, TrashProvider};
use breathly_rules::RiskLevel;

/// L'élément distinct « vider la corbeille » tel que l'analyse le rend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrashElement {
    size: ByteSize,
    count: u64,
}

impl TrashElement {
    /// Identifiant stable, jamais un chemin.
    pub const ID: &'static str = "system-trash";

    #[must_use]
    pub const fn id(self) -> &'static str {
        Self::ID
    }

    #[must_use]
    pub const fn size(self) -> ByteSize {
        self.size
    }

    #[must_use]
    pub const fn count(self) -> u64 {
        self.count
    }

    /// 🟡 : à vérifier, jamais coché par défaut (US-037.1).
    #[must_use]
    pub const fn risk() -> RiskLevel {
        RiskLevel::Review
    }

    #[must_use]
    pub const fn is_selected_by_default() -> bool {
        false
    }
}

/// Lit la taille de la corbeille auprès du fournisseur. Ne modifie rien.
///
/// # Errors
/// [`PlatformError::TrashUnavailable`] si la corbeille ne se lit pas.
pub fn trash_element(trash: &dyn TrashProvider) -> Result<TrashElement, PlatformError> {
    let items = trash.list()?;
    let size = items
        .iter()
        .filter_map(|item| item.size)
        .fold(ByteSize::from_bytes(0), ByteSize::saturating_add);
    let count = u64::try_from(items.len()).unwrap_or(u64::MAX);
    Ok(TrashElement { size, count })
}

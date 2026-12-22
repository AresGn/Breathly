use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};

use breathly_platform::{CanonicalPath, PathAnchor};
use breathly_rules::{RiskLevel, Rule, RuleId};

/// Un élément dont les garde-fous ont été revérifiés au moment d'agir (SEC2, ADR 0018).
///
/// Seul le module des garde-fous le construit : le constructeur n'est pas visible du reste du crate, et aucun
/// `From<PathBuf>` n'existe. Il porte l'**identité** de l'élément (l'ancre : dossiers de la chaîne tenus ouverts
/// sans suivre de lien), pas un chemin revérifié : une suppression n'accepte que lui. Son `Debug` masque le
/// chemin (SEC9).
pub struct VerifiedItem {
    rule: RuleId,
    risk: RiskLevel,
    path: CanonicalPath,
    origin: PathBuf,
    anchor: PathAnchor,
}

impl VerifiedItem {
    pub(super) fn new(rule: &Rule, path: CanonicalPath, anchor: PathAnchor) -> Self {
        Self {
            rule: rule.id().clone(),
            risk: rule.risk(),
            origin: path.display_path(),
            path,
            anchor,
        }
    }

    #[must_use]
    pub const fn rule(&self) -> &RuleId {
        &self.rule
    }

    #[must_use]
    pub const fn risk(&self) -> RiskLevel {
        self.risk
    }

    /// Chemin d'origine, **pour l'historique et l'affichage seulement** (ADR 0018) : une action ne s'appuie jamais
    /// dessus, mais sur son ancre.
    #[must_use]
    pub fn origin(&self) -> &Path {
        &self.origin
    }

    /// Pour interroger de nouveau le système sur cet élément, jamais pour agir.
    pub(super) const fn path(&self) -> &CanonicalPath {
        &self.path
    }

    /// Nom de l'élément ancré.
    #[must_use]
    pub fn file_name(&self) -> &OsStr {
        self.anchor.file_name()
    }

    /// L'identité sur laquelle s'appuient les suppressions. Interne : hors du crate, seuls `CacheItem` et `ReviewItem`
    /// agissent, chacun vers sa destination (ticket #82).
    pub(crate) const fn anchor(&self) -> &PathAnchor {
        &self.anchor
    }
}

impl fmt::Debug for VerifiedItem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VerifiedItem")
            .field("rule", &self.rule)
            .field("risk", &self.risk)
            .finish_non_exhaustive()
    }
}

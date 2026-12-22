//! Lecture d'un élément avant d'agir : la seule que simulation et exécuteur partagent. Ils ne peuvent pas diverger.

use breathly_platform::{ByteSize, MeasureError};

use super::actionable::Actionable;
use super::plan::SelectedItem;
use super::reason::Reason;
use crate::{Candidate, Guardrails, Refusal};

/// Un élément revérifié, prêt pour son action. L'ancre de `item` vit jusqu'à la fin de l'action (ADR 0018).
pub(super) struct Ready {
    pub item: Actionable,
    pub size: ByteSize,
}

pub(super) enum Inspected {
    Ready(Ready),
    Skip(Reason),
    Fail(Reason),
}

/// Revérifie les garde-fous (SEC2), puis mesure l'élément. Ne modifie rien.
pub(super) fn inspect(guardrails: &Guardrails<'_>, selected: &SelectedItem) -> Inspected {
    let verified = match guardrails.verify(&Candidate {
        rule: &selected.rule,
        roots: &selected.roots,
        path: &selected.path,
    }) {
        Ok(verified) => verified,
        Err(refusal) => return Inspected::Skip(Reason::from(&refusal)),
    };
    let Some(item) = Actionable::sort(verified) else {
        return Inspected::Skip(Reason::from(&Refusal::NotSelectable));
    };
    match item.byte_size() {
        Ok(size) => Inspected::Ready(Ready { item, size }),
        Err(error @ MeasureError::CrossVolume) => Inspected::Skip(Reason::from(error)),
        Err(error @ MeasureError::Failed) => Inspected::Fail(Reason::from(error)),
    }
}

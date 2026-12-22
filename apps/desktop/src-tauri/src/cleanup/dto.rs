//! Résumé d'un nettoyage pour l'interface (US-030.4, US-036). Aucun chemin : l'interface retrouve chaque élément par
//! l'identifiant que la simulation lui a donné.

use breathly_disk::{CleanupReport, CleanupState, Destination, ItemReport, ItemState, Reason};
use serde::Serialize;

use super::work::count;

/// Fin d'un nettoyage (design 0001 §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) enum CleanupEnd {
    Completed,
    /// Tout est traité, avec au moins une erreur ou un élément ignoré.
    CompletedWithErrors,
    /// Arrêté par l'utilisateur.
    Stopped,
    /// L'historique a cessé d'être inscriptible : plus rien n'a été supprimé.
    Aborted,
    /// Breathly s'est interrompu sur un défaut : le résumé dit ce qui était fait à cet instant.
    Interrupted,
}

/// Où un élément est allé (ADR 0005).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) enum CleanupDestination {
    Trash,
    Permanent,
}

/// Pourquoi un élément est ignoré ou en erreur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) struct CleanupReason {
    /// Code stable (`guard.in_use`, …).
    pub code: &'static str,
    /// Clé du texte d'explication (`errors.<code>`).
    pub key: &'static str,
}

/// Ce qu'un élément est devenu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) enum CleanupItemOutcome {
    Deleted {
        destination: CleanupDestination,
        size_bytes: u64,
    },
    Skipped {
        reason: CleanupReason,
    },
    Failed {
        reason: CleanupReason,
    },
    /// Laissé en place, sans avoir été examiné.
    Untouched,
    /// Le nettoyage s'est interrompu pendant cet élément : son sort est inconnu.
    Uncertain,
}

/// Un élément du résumé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) struct CleanupSummaryItem {
    /// Identifiant donné par la simulation.
    pub id: String,
    pub outcome: CleanupItemOutcome,
}

/// Résumé final, avec ses deux chiffres (ADR 0005).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) struct CleanupSummary {
    pub end: CleanupEnd,
    /// Octets envoyés à la corbeille : pas encore libérés.
    pub trashed_bytes: u64,
    /// Octets réellement libérés.
    pub freed_bytes: u64,
    /// Nombre d'éléments traités : supprimés, ignorés ou en erreur.
    pub processed: u64,
    /// Nombre d'éléments non faits.
    pub untouched: u64,
    pub items: Vec<CleanupSummaryItem>,
}

/// Se lit seulement quand la tâche est terminée : un état `Running` est donc une interruption.
impl From<&CleanupReport> for CleanupSummary {
    fn from(report: &CleanupReport) -> Self {
        Self {
            end: end_of(report.state()),
            trashed_bytes: report.trashed().bytes(),
            freed_bytes: report.freed_now().bytes(),
            processed: count(report.processed()),
            untouched: count(report.untouched()),
            items: report.items().iter().map(summary_item).collect(),
        }
    }
}

const fn end_of(state: CleanupState) -> CleanupEnd {
    match state {
        CleanupState::Completed => CleanupEnd::Completed,
        CleanupState::CompletedWithErrors => CleanupEnd::CompletedWithErrors,
        CleanupState::Stopped => CleanupEnd::Stopped,
        CleanupState::Aborted => CleanupEnd::Aborted,
        CleanupState::Running => CleanupEnd::Interrupted,
    }
}

fn summary_item(item: &ItemReport) -> CleanupSummaryItem {
    CleanupSummaryItem {
        id: item.id.as_str().to_owned(),
        outcome: outcome_of(item.state),
    }
}

const fn outcome_of(state: ItemState) -> CleanupItemOutcome {
    match state {
        ItemState::Waiting => CleanupItemOutcome::Untouched,
        ItemState::Acting => CleanupItemOutcome::Uncertain,
        ItemState::Done { destination, size } => CleanupItemOutcome::Deleted {
            destination: destination_of(destination),
            size_bytes: size.bytes(),
        },
        ItemState::Skipped(reason) => CleanupItemOutcome::Skipped {
            reason: reason_of(reason),
        },
        ItemState::Failed(reason) => CleanupItemOutcome::Failed {
            reason: reason_of(reason),
        },
    }
}

const fn destination_of(destination: Destination) -> CleanupDestination {
    match destination {
        Destination::Trash => CleanupDestination::Trash,
        Destination::Permanent => CleanupDestination::Permanent,
    }
}

const fn reason_of(reason: Reason) -> CleanupReason {
    CleanupReason {
        code: reason.code,
        key: reason.translation_key,
    }
}

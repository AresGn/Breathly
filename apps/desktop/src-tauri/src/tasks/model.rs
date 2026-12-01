//! Identifiants, sorte, état et jeton d'annulation d'une tâche (design 0001 §1).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

/// Identifiant opaque d'une tâche. L'interface ne transmet que celui-ci (SEC3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct TaskId(u64);

impl TaskId {
    pub(crate) const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    #[must_use]
    pub(crate) const fn get(self) -> u64 {
        self.0
    }
}

/// Sorte de tâche. Une seule instance de chaque sorte peut être en cours (US-001.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(crate) enum TaskKind {
    Diagnostic,
    DiskAnalysis,
    Cleanup,
}

impl TaskKind {
    #[must_use]
    pub(crate) const fn as_code(self) -> &'static str {
        match self {
            Self::Diagnostic => "diagnostic",
            Self::DiskAnalysis => "disk_analysis",
            Self::Cleanup => "cleanup",
        }
    }

    #[must_use]
    pub(super) const fn worker_name(self) -> &'static str {
        match self {
            Self::Diagnostic => "breathly-diagnostic",
            Self::DiskAnalysis => "breathly-analyse-disque",
            Self::Cleanup => "breathly-nettoyage",
        }
    }

    #[must_use]
    pub(super) const fn relay_name(self) -> &'static str {
        match self {
            Self::Diagnostic => "breathly-relais-diagnostic",
            Self::DiskAnalysis => "breathly-relais-disque",
            Self::Cleanup => "breathly-relais-nettoyage",
        }
    }
}

/// État d'une tâche. Fermé : les `match` n'ont pas de branche `_` (design 0001 §1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TaskStatus {
    Inactive,
    Running,
    Done,
    Cancelled,
    Failed,
}

/// Issue d'un travail qui s'est terminé sans plantage.
#[derive(Debug)]
#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(crate) enum TaskOutcome {
    Done,
    Cancelled,
    Failed(crate::error::AppError),
}

/// Jeton d'annulation coopérative. Le cœur le consulte entre deux éléments (ADR 0013).
#[derive(Debug, Clone)]
pub(crate) struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl CancellationToken {
    pub(super) fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    #[must_use]
    #[allow(dead_code, reason = "consulté par les tâches longues (#61, #86, #113)")]
    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}

/// Clé de traduction d'une étape. Jamais un texte libre ni un chemin (SEC9, ADR 0015).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code, reason = "utilisé par ProgressTx::step (#61, #86, #113)")]
pub(crate) struct StepKey(&'static str);

impl StepKey {
    /// Accepte une clé du catalogue (`progress.disk.scan`). Refuse un chemin ou une phrase.
    #[must_use]
    #[allow(dead_code, reason = "utilisé par les tâches longues (#61, #86, #113)")]
    pub(crate) fn parse(key: &'static str) -> Option<Self> {
        if !is_translation_key(key) {
            return None;
        }
        Some(Self(key))
    }

    #[must_use]
    #[allow(dead_code, reason = "utilisé par ProgressTx::step (#61, #86, #113)")]
    pub(crate) const fn as_str(self) -> &'static str {
        self.0
    }
}

#[allow(dead_code, reason = "utilisé par StepKey::parse (#61, #86, #113)")]
fn is_translation_key(key: &str) -> bool {
    let Some(first) = key.bytes().next() else {
        return false;
    };
    if !first.is_ascii_lowercase() {
        return false;
    }
    let letters = key
        .bytes()
        .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'));
    letters && !key.ends_with('.') && !key.contains("..")
}

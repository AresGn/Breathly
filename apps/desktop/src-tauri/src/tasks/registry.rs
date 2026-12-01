//! Registre : au plus une tâche par sorte, annulation coopérative, fils nommés (ADR 0013).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use super::coalesce::PROGRESS_COALESCE_INTERVAL;
use super::event::ProgressEvent;
use super::failure::{already_running, id_exhausted, not_running, spawn_failed, unknown_id};
use super::model::{CancellationToken, TaskId, TaskKind, TaskOutcome, TaskStatus};
use super::progress::ProgressTx;
use super::relay::{self, RelayConfig};
use super::sink::ProgressSink;
use super::worker::{self, Job};
use crate::error::AppError;

/// Travail fourni par la commande de lancement. Il ne voit que le jeton et les étapes.
#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(crate) type TaskWork =
    Box<dyn FnOnce(&CancellationToken, &mut ProgressTx) -> TaskOutcome + Send>;

/// Demande de lancement. Le registre rend la main tout de suite avec l'identifiant.
#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(crate) struct StartTask {
    pub kind: TaskKind,
    pub work: TaskWork,
    pub sink: Box<dyn ProgressSink>,
}

pub(super) struct Inner {
    #[allow(
        dead_code,
        reason = "start est branché par les commandes de lancement (#61, #86, #113)"
    )]
    next_id: u64,
    #[allow(
        dead_code,
        reason = "start est branché par les commandes de lancement (#61, #86, #113)"
    )]
    interval: Duration,
    tasks: HashMap<TaskId, Record>,
    running: HashMap<TaskKind, TaskId>,
    #[allow(
        dead_code,
        reason = "start est branché par les commandes de lancement (#61, #86, #113)"
    )]
    latest: HashMap<TaskKind, TaskId>,
}

struct Record {
    kind: TaskKind,
    status: TaskStatus,
    token: CancellationToken, // secret-scan: allow
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
struct Registered {
    id: TaskId,
    kind: TaskKind,
    token: CancellationToken, // secret-scan: allow
    interval: Duration,
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
struct Launch {
    registered: Registered,
    sender: std::sync::mpsc::Sender<ProgressEvent>,
    receiver: std::sync::mpsc::Receiver<ProgressEvent>,
    work: TaskWork,
    sink: Box<dyn ProgressSink>,
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(super) type ThreadSpawner<'a> =
    &'a mut dyn FnMut(&str, TaskKind, Box<dyn FnOnce() + Send>) -> Result<(), AppError>;

/// Suivi des tâches de la fenêtre. Partagé avec les fils, testé sans Tauri.
#[derive(Clone)]
pub(crate) struct TaskRegistry {
    inner: Arc<Mutex<Inner>>,
}

impl TaskRegistry {
    #[must_use]
    pub(crate) fn new() -> Self {
        Self::with_interval(PROGRESS_COALESCE_INTERVAL)
    }

    #[must_use]
    pub(crate) fn with_interval(interval: Duration) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                next_id: 1,
                interval,
                tasks: HashMap::new(),
                running: HashMap::new(),
                latest: HashMap::new(),
            })),
        }
    }

    /// # Errors
    ///
    /// `tasks.already_running` si une tâche de la même sorte est en cours.
    /// `tasks.spawn_failed` si le fil n'a pas pu être créé. `tasks.id_exhausted` si le compteur est plein.
    #[allow(
        dead_code,
        reason = "start est branché par les commandes de lancement (#61, #86, #113)"
    )]
    pub(crate) fn start(&self, request: StartTask) -> Result<TaskId, AppError> {
        self.start_with(request, &mut spawn_thread)
    }

    #[allow(
        dead_code,
        reason = "point d'injection de tests pour l'échec de création de fil"
    )]
    pub(super) fn start_with(
        &self,
        request: StartTask,
        spawner: ThreadSpawner<'_>,
    ) -> Result<TaskId, AppError> {
        let registered = self.register(request.kind)?;
        let (sender, receiver) = std::sync::mpsc::channel();
        self.launch(
            Launch {
                registered,
                sender,
                receiver,
                work: request.work,
                sink: request.sink,
            },
            spawner,
        )
    }

    /// # Errors
    ///
    /// `tasks.unknown_id` si l'identifiant est inconnu. `tasks.not_running` s'il n'est plus en cours.
    pub(crate) fn cancel(&self, id: TaskId) -> Result<(), AppError> {
        let inner = lock(&self.inner);
        let Some(record) = inner.tasks.get(&id) else {
            return Err(unknown_id(id));
        };
        match record.status {
            TaskStatus::Running => {
                record.token.cancel();
                Ok(())
            }
            TaskStatus::Inactive
            | TaskStatus::Done
            | TaskStatus::Cancelled
            | TaskStatus::Failed => Err(not_running(id)),
        }
    }

    #[must_use]
    #[allow(
        dead_code,
        reason = "start est branché par les commandes de lancement (#61, #86, #113)"
    )]
    pub(crate) fn status(&self, id: TaskId) -> Option<TaskStatus> {
        lock(&self.inner).tasks.get(&id).map(|record| record.status)
    }

    #[must_use]
    #[allow(
        dead_code,
        reason = "start est branché par les commandes de lancement (#61, #86, #113)"
    )]
    pub(crate) fn kind_status(&self, kind: TaskKind) -> TaskStatus {
        let inner = lock(&self.inner);
        let Some(id) = inner.latest.get(&kind).copied() else {
            return TaskStatus::Inactive;
        };
        inner
            .tasks
            .get(&id)
            .map_or(TaskStatus::Inactive, |record| record.status)
    }

    #[allow(
        dead_code,
        reason = "start est branché par les commandes de lancement (#61, #86, #113)"
    )]
    fn register(&self, kind: TaskKind) -> Result<Registered, AppError> {
        let mut inner = lock(&self.inner);
        if inner.running.contains_key(&kind) {
            return Err(already_running(kind));
        }
        let raw = inner.next_id;
        inner.next_id = raw.checked_add(1).ok_or_else(id_exhausted)?;
        let registered = Registered {
            id: TaskId::from_raw(raw),
            kind,
            token: CancellationToken::new(),
            interval: inner.interval,
        };
        inner.tasks.insert(
            registered.id,
            Record {
                kind,
                status: TaskStatus::Running,
                token: registered.token.clone(), // secret-scan: allow
            },
        );
        inner.running.insert(kind, registered.id);
        inner.latest.insert(kind, registered.id);
        Ok(registered)
    }

    #[allow(
        dead_code,
        reason = "start est branché par les commandes de lancement (#61, #86, #113)"
    )]
    fn launch(&self, parts: Launch, spawner: ThreadSpawner<'_>) -> Result<TaskId, AppError> {
        let id = parts.registered.id;
        if let Err(error) = self.spawn_both(parts, spawner) {
            self.fail_launch(id);
            return Err(error);
        }
        Ok(id)
    }

    #[allow(
        dead_code,
        reason = "start est branché par les commandes de lancement (#61, #86, #113)"
    )]
    fn fail_launch(&self, id: TaskId) {
        finish_shared(&self.inner, id, TaskStatus::Failed);
    }

    #[allow(
        dead_code,
        reason = "start est branché par les commandes de lancement (#61, #86, #113)"
    )]
    fn spawn_both(&self, parts: Launch, spawner: ThreadSpawner<'_>) -> Result<(), AppError> {
        let Launch {
            registered,
            sender,
            receiver,
            work,
            sink,
        } = parts;
        let kind = registered.kind;
        let relay = RelayConfig {
            kind,
            receiver,
            sink,
            interval: registered.interval,
        };
        spawner(kind.relay_name(), kind, Box::new(move || relay::run(relay)))?;
        let failure_tx = sender.clone();
        let job = Job {
            shared: Arc::clone(&self.inner),
            id: registered.id,
            kind,
            token: registered.token, // secret-scan: allow
            sender,
            work,
        };
        let result = spawner(
            kind.worker_name(),
            kind,
            Box::new(move || worker::run_job(job)),
        );
        if let Err(ref error) = result {
            notify_spawn_failure(&failure_tx, error);
        }
        result
    }
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
fn notify_spawn_failure(sender: &std::sync::mpsc::Sender<ProgressEvent>, error: &AppError) {
    // Relais déjà démarré : livrer `failed` explicitement pour fermer le flux sans erreur `ended_without_terminal`.
    if sender
        .send(ProgressEvent::Failed {
            error: error.clone(),
        })
        .is_err()
    {
        tracing::warn!(code = "tasks.relay_closed");
    }
}

impl Default for TaskRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(super) fn finish_shared(shared: &Mutex<Inner>, id: TaskId, status: TaskStatus) {
    let mut inner = lock(shared);
    let Some(record) = inner.tasks.get_mut(&id) else {
        return;
    };
    let kind = record.kind;
    record.status = status;
    if inner.running.get(&kind).copied() == Some(id) {
        inner.running.remove(&kind);
    }
}

fn lock(inner: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(|poisoned| {
        tracing::error!(code = "tasks.lock_poisoned");
        poisoned.into_inner()
    })
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
fn spawn_thread(
    name: &str,
    kind: TaskKind,
    work: Box<dyn FnOnce() + Send>,
) -> Result<(), AppError> {
    let Ok(handle) = thread::Builder::new().name(name.to_owned()).spawn(work) else {
        tracing::error!(code = "tasks.spawn_failed", kind = kind.as_code());
        return Err(spawn_failed(kind));
    };
    drop(handle);
    Ok(())
}

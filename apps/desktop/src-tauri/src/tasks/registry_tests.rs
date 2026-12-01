//! Comportement du registre, sans fenêtre ni Tauri.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::event::ProgressEvent;
use super::failure::spawn_failed;
use super::model::{StepKey, TaskId, TaskKind, TaskOutcome, TaskStatus};
use super::progress::StepUpdate;
use super::registry::{StartTask, TaskRegistry};
use super::sink::{ProgressSink, SinkClosed};
use crate::error::{ErrorCode, ErrorKey};

fn key() -> StepKey {
    StepKey::parse("progress.test.item").expect("clé de test")
}

pub(super) fn measure(done: u64, total: u64) -> StepUpdate {
    StepUpdate {
        done,
        total: Some(total),
        step: key(),
    }
}

pub(super) fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) struct Memory {
    events: Arc<Mutex<Vec<ProgressEvent>>>,
    closed: Arc<AtomicBool>,
    fail: bool,
}

impl ProgressSink for Memory {
    fn send_event(&mut self, event: ProgressEvent) -> Result<(), SinkClosed> {
        locked(&self.events).push(event);
        if self.fail { Err(SinkClosed) } else { Ok(()) }
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
    }
}

pub(super) struct Captured {
    pub(super) events: Arc<Mutex<Vec<ProgressEvent>>>,
    pub(super) closed: Arc<AtomicBool>,
}

pub(super) fn memory(fail: bool) -> (Box<Memory>, Captured) {
    let captured = Captured {
        events: Arc::new(Mutex::new(Vec::new())),
        closed: Arc::new(AtomicBool::new(false)),
    };
    let sink = Box::new(Memory {
        events: Arc::clone(&captured.events),
        closed: Arc::clone(&captured.closed),
        fail,
    });
    (sink, captured)
}

fn snapshot(events: &Mutex<Vec<ProgressEvent>>) -> Vec<ProgressEvent> {
    locked(events).clone()
}

pub(super) fn wait_status(registry: &TaskRegistry, id: TaskId, expected: TaskStatus) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while registry.status(id) != Some(expected) {
        assert!(Instant::now() < deadline, "état {expected:?} non atteint");
        thread::sleep(Duration::from_millis(2));
    }
}

pub(super) fn wait_terminal(events: &Mutex<Vec<ProgressEvent>>) -> Vec<ProgressEvent> {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let seen = snapshot(events);
        if seen.iter().any(is_terminal) {
            return seen;
        }
        assert!(Instant::now() < deadline, "message terminal absent");
        thread::sleep(Duration::from_millis(2));
    }
}

pub(super) fn is_terminal(event: &ProgressEvent) -> bool {
    match event {
        ProgressEvent::Finished | ProgressEvent::Cancelled | ProgressEvent::Failed { .. } => true,
        ProgressEvent::Started | ProgressEvent::Step { .. } => false,
    }
}

#[test]
fn a_kind_is_inactive_until_it_starts() {
    let registry = TaskRegistry::new();
    assert_eq!(
        registry.kind_status(TaskKind::Diagnostic),
        TaskStatus::Inactive
    );
    assert_eq!(
        registry.kind_status(TaskKind::DiskAnalysis),
        TaskStatus::Inactive
    );
    assert_eq!(
        registry.kind_status(TaskKind::Cleanup),
        TaskStatus::Inactive
    );
}

#[test]
fn diagnostic_and_disk_run_together_but_a_second_disk_is_refused() {
    let registry = TaskRegistry::new();
    let (release_diag, diag_rx) = std::sync::mpsc::channel();
    let (release_disk, disk_rx) = std::sync::mpsc::channel();
    let diagnostic = hold(&registry, TaskKind::Diagnostic, diag_rx);
    let disk = hold(&registry, TaskKind::DiskAnalysis, disk_rx);
    assert_already_running(&registry);
    assert_eq!(registry.status(diagnostic), Some(TaskStatus::Running));
    assert_eq!(registry.status(disk), Some(TaskStatus::Running));
    release_diag.send(()).expect("libérer le diagnostic");
    release_disk.send(()).expect("libérer le disque");
    wait_status(&registry, diagnostic, TaskStatus::Done);
    wait_status(&registry, disk, TaskStatus::Done);
}

fn hold(registry: &TaskRegistry, kind: TaskKind, release: std::sync::mpsc::Receiver<()>) -> TaskId {
    let (sink, _) = memory(false);
    registry
        .start(StartTask {
            kind,
            sink,
            work: Box::new(move |_token, _progress| {
                release.recv().expect("reprise");
                TaskOutcome::Done
            }),
        })
        .expect("lancement")
}

fn assert_already_running(registry: &TaskRegistry) {
    let (extra_sink, _) = memory(false);
    let refused = registry
        .start(StartTask {
            kind: TaskKind::DiskAnalysis,
            sink: extra_sink,
            work: Box::new(|_token, _progress| TaskOutcome::Done),
        })
        .expect_err("second disque");
    assert_eq!(refused.code, ErrorCode::TasksAlreadyRunning);
    assert_eq!(refused.key, ErrorKey::TasksAlreadyRunning);
    assert_eq!(
        refused.params.get("kind").map(String::as_str),
        Some("disk_analysis")
    );
}

#[test]
fn a_finished_kind_can_start_again() {
    let registry = TaskRegistry::with_interval(Duration::ZERO);
    let first = run_to_done(&registry, TaskKind::Cleanup);
    assert_eq!(registry.status(first), Some(TaskStatus::Done));
    let second = run_to_done(&registry, TaskKind::Cleanup);
    assert_ne!(first, second);
    assert_eq!(registry.status(first), Some(TaskStatus::Done));
    assert_eq!(registry.kind_status(TaskKind::Cleanup), TaskStatus::Done);
}

fn run_to_done(registry: &TaskRegistry, kind: TaskKind) -> TaskId {
    let (sink, captured) = memory(false);
    let id = registry
        .start(StartTask {
            kind,
            sink,
            work: Box::new(|_token, progress| {
                progress.step(measure(1, 1));
                TaskOutcome::Done
            }),
        })
        .expect("lancement");
    wait_status(registry, id, TaskStatus::Done);
    let _seen = wait_terminal(&captured.events);
    id
}

#[test]
fn a_task_can_restart_immediately_after_receiving_the_terminal_event() {
    let registry = TaskRegistry::with_interval(Duration::ZERO);
    for iteration in 0..25 {
        let (sink, captured) = memory(false);
        let id = registry
            .start(StartTask {
                kind: TaskKind::Diagnostic,
                sink,
                work: Box::new(move |_token, _progress| {
                    if iteration % 2 == 0 {
                        TaskOutcome::Done
                    } else {
                        TaskOutcome::Cancelled
                    }
                }),
            })
            .expect("lancement");
        let _seen = wait_terminal(&captured.events);
        let cancel_err = registry.cancel(id).expect_err("déjà terminée au terminal");
        assert_eq!(cancel_err.code, ErrorCode::TasksNotRunning);
    }
}

#[test]
fn worker_spawn_failure_releases_kind_and_sends_failed_to_sink() {
    let registry = TaskRegistry::with_interval(Duration::ZERO);
    let (sink, captured) = memory(false);
    let error = start_failing_worker(&registry, sink);
    assert_eq!(error.code, ErrorCode::TasksSpawnFailed);
    assert_eq!(
        registry.kind_status(TaskKind::DiskAnalysis),
        TaskStatus::Failed
    );
    let seen = wait_terminal(&captured.events);
    assert!(matches!(
        seen.last(),
        Some(ProgressEvent::Failed { error }) if error.code == ErrorCode::TasksSpawnFailed
    ));
    let (again, _) = memory(false);
    let restarted = registry
        .start(StartTask {
            kind: TaskKind::DiskAnalysis,
            sink: again,
            work: Box::new(|_token, _progress| TaskOutcome::Done),
        })
        .expect("sorte libérée après échec de lancement");
    wait_status(&registry, restarted, TaskStatus::Done);
}

fn start_failing_worker(registry: &TaskRegistry, sink: Box<Memory>) -> crate::error::AppError {
    let mut attempts = 0_u8;
    registry
        .start_with(
            StartTask {
                kind: TaskKind::DiskAnalysis,
                sink,
                work: Box::new(|_token, _progress| TaskOutcome::Done),
            },
            &mut |name, kind, work| {
                attempts += 1;
                if attempts == 1 {
                    let handle = thread::Builder::new().name(name.to_owned()).spawn(work);
                    drop(handle.expect("fil relais"));
                    Ok(())
                } else {
                    Err(spawn_failed(kind))
                }
            },
        )
        .expect_err("échec du fil de travail")
}

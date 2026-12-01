//! Scénarios du registre : annulation, progression ordonnée, coalescence sur un fil.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use super::event::ProgressEvent;
use super::model::{TaskId, TaskKind, TaskOutcome, TaskStatus};
use super::registry::{StartTask, TaskRegistry};
use super::registry_tests::{is_terminal, locked, measure, memory, wait_status, wait_terminal};
use crate::error::{ErrorCode, ErrorKey};

#[test]
fn cancel_unknown_id_is_a_typed_error() {
    let registry = TaskRegistry::new();
    let error = registry.cancel(TaskId::from_raw(99)).expect_err("inconnu");
    assert_eq!(error.code, ErrorCode::TasksUnknownId);
    assert_eq!(error.key, ErrorKey::TasksUnknownId);
    assert_eq!(error.params.get("id").map(String::as_str), Some("99"));
}

#[test]
fn cancel_drops_partial_work_and_writes_no_file() {
    let sandbox = tempfile::tempdir().expect("dossier temporaire");
    let marker = sandbox.path().join("marque");
    let published = Arc::new(Mutex::new(None));
    let (reached_tx, reached_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let registry = TaskRegistry::with_interval(Duration::ZERO);
    let (sink, captured) = memory(false);
    let id = registry
        .start(StartTask {
            kind: TaskKind::Cleanup,
            sink,
            work: cleanup_work(CleanupWork {
                reached: reached_tx,
                release: release_rx,
                published: Arc::clone(&published),
                marker: marker.clone(),
            }),
        })
        .expect("lancement");
    reached_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("démarrage");
    registry.cancel(id).expect("annulation");
    release_tx.send(()).expect("reprise");
    wait_status(&registry, id, TaskStatus::Cancelled);
    assert_cancel_dropped(
        &registry,
        id,
        &CancelCheck {
            marker: &marker,
            published: &published,
            captured: &captured,
        },
    );
}

struct CleanupWork {
    reached: std::sync::mpsc::Sender<()>,
    release: std::sync::mpsc::Receiver<()>,
    published: Arc<Mutex<Option<Vec<u64>>>>,
    marker: std::path::PathBuf,
}

fn cleanup_work(input: CleanupWork) -> super::registry::TaskWork {
    Box::new(move |token, progress| {
        assert_eq!(thread::current().name(), Some("breathly-nettoyage"));
        progress.step(measure(1, 2));
        input.reached.send(()).expect("signal");
        input.release.recv().expect("reprise");
        if token.is_cancelled() {
            return TaskOutcome::Cancelled;
        }
        *locked(&input.published) = Some(vec![1, 2]);
        std::fs::write(&input.marker, b"ok").expect("écriture de test");
        progress.step(measure(2, 2));
        TaskOutcome::Done
    })
}

struct CancelCheck<'a> {
    marker: &'a std::path::Path,
    published: &'a Mutex<Option<Vec<u64>>>,
    captured: &'a super::registry_tests::Captured,
}

fn assert_cancel_dropped(registry: &TaskRegistry, id: TaskId, check: &CancelCheck<'_>) {
    assert!(
        !check.marker.exists(),
        "une annulation ne crée pas de fichier"
    );
    assert!(
        locked(check.published).is_none(),
        "le résultat partiel est jeté"
    );
    let seen = wait_terminal(&check.captured.events);
    assert_eq!(seen.iter().filter(|event| is_terminal(event)).count(), 1);
    assert!(matches!(seen.last(), Some(ProgressEvent::Cancelled)));
    assert!(
        check
            .captured
            .closed
            .load(std::sync::atomic::Ordering::Acquire)
    );
    let finished = registry.cancel(id).expect_err("déjà annulée");
    assert_eq!(finished.code, ErrorCode::TasksNotRunning);
}

#[test]
fn progress_is_increasing_complete_and_ordered() {
    let registry = TaskRegistry::with_interval(Duration::ZERO);
    let (sink, captured) = memory(false);
    let seen_name = Arc::new(Mutex::new(None));
    let name_slot = Arc::clone(&seen_name);
    let id = registry
        .start(StartTask {
            kind: TaskKind::DiskAnalysis,
            sink,
            work: Box::new(move |_token, progress| {
                *locked(&name_slot) = thread::current().name().map(str::to_owned);
                for done in 1..=20 {
                    progress.step(measure(done, 20));
                }
                TaskOutcome::Done
            }),
        })
        .expect("lancement");
    let seen = wait_terminal(&captured.events);
    wait_status(&registry, id, TaskStatus::Done);
    assert_eq!(
        locked(&seen_name).as_deref(),
        Some("breathly-analyse-disque")
    );
    assert_eq!(seen.first(), Some(&ProgressEvent::Started));
    assert_eq!(seen.last(), Some(&ProgressEvent::Finished));
    assert_eq!(seen.iter().filter(|event| is_terminal(event)).count(), 1);
    let dones: Vec<u64> = seen.iter().filter_map(step_done).collect();
    assert_eq!(dones, (1..=20).collect::<Vec<_>>());
    assert!(captured.closed.load(std::sync::atomic::Ordering::Acquire));
}

fn step_done(event: &ProgressEvent) -> Option<u64> {
    match event {
        ProgressEvent::Step { done, .. } => Some(*done),
        ProgressEvent::Started
        | ProgressEvent::Finished
        | ProgressEvent::Cancelled
        | ProgressEvent::Failed { .. } => None,
    }
}

#[test]
fn a_fast_burst_keeps_the_last_step_only() {
    let registry = TaskRegistry::with_interval(Duration::from_hours(1));
    let (sink, captured) = memory(false);
    let id = registry
        .start(StartTask {
            kind: TaskKind::Diagnostic,
            sink,
            work: Box::new(|_token, progress| {
                assert_eq!(thread::current().name(), Some("breathly-diagnostic"));
                for done in 1..=15 {
                    progress.step(measure(done, 15));
                }
                TaskOutcome::Done
            }),
        })
        .expect("lancement");
    let seen = wait_terminal(&captured.events);
    wait_status(&registry, id, TaskStatus::Done);
    assert_eq!(
        seen,
        vec![
            ProgressEvent::Started,
            ProgressEvent::Step {
                done: 15,
                total: Some(15),
                step: "progress.test.item".to_owned(),
            },
            ProgressEvent::Finished,
        ]
    );
}

//! Gardes : pas de Tauri dans la logique, pas de tokio dans le cœur, panique = unwind.

use std::fs;
use std::panic::AssertUnwindSafe;
use std::path::Path;
use std::sync::{Arc, Mutex, Once, OnceLock};
use std::time::Duration;

use super::event::ProgressEvent;
use super::model::{CLEANUP_STEP, StepKey, TaskKind, TaskOutcome, TaskStatus};
use super::registry::{StartTask, TaskRegistry};
use crate::COMMANDS;
use crate::error::{AppError, ErrorCode, ErrorKey};

use super::registry_tests::{locked, memory, wait_status, wait_terminal};

#[test]
fn panicking_task_fails_releases_the_kind_and_profile_unwinds() {
    assert_profile_keeps_unwind();
    let registry = TaskRegistry::with_interval(Duration::ZERO);
    let (sink, captured) = memory(false);
    let id = registry
        .start(StartTask {
            kind: TaskKind::Diagnostic,
            sink,
            work: Box::new(|_token, _progress| panic!("tâche factice")),
        })
        .expect("lancement");
    wait_status(&registry, id, TaskStatus::Failed);
    let seen = wait_terminal(&captured.events);
    let error = failed_error(seen.last());
    assert_eq!(error.code, ErrorCode::TasksPanicked);
    assert_eq!(error.key, ErrorKey::TasksPanicked);
    assert_eq!(
        error.params.get("kind").map(String::as_str),
        Some("diagnostic")
    );
    let (again, _) = memory(false);
    registry
        .start(StartTask {
            kind: TaskKind::Diagnostic,
            sink: again,
            work: Box::new(|_token, _progress| TaskOutcome::Done),
        })
        .expect("le verrou est libéré après la panique");
}

#[test]
fn a_closed_window_is_logged_and_does_not_stop_the_task() {
    let buffer = log_buffer();
    let reached = Arc::new(Mutex::new(false));
    let flag = Arc::clone(&reached);
    let registry = TaskRegistry::with_interval(Duration::ZERO);
    let (sink, captured) = memory(true);
    let id = registry
        .start(StartTask {
            kind: TaskKind::Cleanup,
            sink,
            work: Box::new(move |_token, progress| {
                progress.step(super::progress::StepUpdate {
                    done: 1,
                    total: Some(1),
                    step: StepKey::parse("progress.test.item").expect("clé"),
                });
                *locked(&flag) = true;
                TaskOutcome::Done
            }),
        })
        .expect("lancement");
    wait_status(&registry, id, TaskStatus::Done);
    assert!(
        *locked(&reached),
        "la tâche va au bout malgré l'échec d'envoi"
    );
    let _seen = wait_terminal(&captured.events);
    assert!(captured.closed.load(std::sync::atomic::Ordering::Acquire));
    let bytes = locked(&buffer);
    let text = String::from_utf8_lossy(bytes.as_slice());
    assert!(
        text.contains("tasks.progress_undelivered"),
        "journal : {text}"
    );
}

#[test]
fn step_key_rejects_a_path_and_free_text() {
    assert!(StepKey::parse("progress.disk.scan").is_some());
    assert!(StepKey::parse("/home/personne/cache").is_none());
    assert!(StepKey::parse("C:\\Users\\cache").is_none());
    assert!(StepKey::parse("Analyse du disque").is_none());
    assert!(StepKey::parse("").is_none());
    assert_eq!(
        StepKey::parse(CLEANUP_STEP.as_str()),
        Some(CLEANUP_STEP),
        "la constante suit la même règle"
    );
}

#[test]
fn progress_event_has_no_result_payload() {
    let started = serde_json::to_value(ProgressEvent::Started).expect("json");
    assert_eq!(started, serde_json::json!({"kind": "started"}));
    let step = ProgressEvent::Step {
        done: 2,
        total: None,
        step: "progress.disk.scan".to_owned(),
    };
    let value = serde_json::to_value(step).expect("json");
    assert_eq!(
        value,
        serde_json::json!({"kind": "step", "done": 2, "step": "progress.disk.scan"})
    );
    assert!(value.get("result").is_none());
    assert!(value.get("total").is_none());
}

#[test]
fn analysis_commands_wait_for_their_contract() {
    for name in ["cancel_task", "start_cleanup", "get_task_result"] {
        assert!(COMMANDS.contains(&name), "{name} manque");
    }
    for name in ["start_diagnostic", "start_disk_analysis"] {
        assert!(
            !COMMANDS.contains(&name),
            "{name} arrive avec le ticket #61"
        );
    }
}

#[test]
fn registry_logic_does_not_name_tauri() {
    let sources = [
        include_str!("model.rs"),
        include_str!("event.rs"),
        include_str!("failure.rs"),
        include_str!("progress.rs"),
        include_str!("coalesce.rs"),
        include_str!("relay.rs"),
        include_str!("registry.rs"),
        include_str!("worker.rs"),
        include_str!("sink.rs"),
    ];
    for source in sources {
        assert!(
            !source.contains("tauri"),
            "la logique du registre ne dépend pas de Tauri"
        );
    }
}

#[test]
fn core_crates_do_not_depend_on_tokio() {
    let root = workspace_root();
    for name in [
        "breathly-platform",
        "breathly-rules",
        "breathly-diagnose",
        "breathly-disk",
    ] {
        let manifest = root.join("crates").join(name).join("Cargo.toml");
        let text = fs::read_to_string(&manifest).expect("manifeste");
        assert!(
            !declares_tokio(&text),
            "{} ne dépend pas de tokio",
            manifest.display()
        );
    }
}

fn failed_error(event: Option<&ProgressEvent>) -> &AppError {
    match event {
        Some(ProgressEvent::Failed { error }) => error,
        Some(
            ProgressEvent::Started
            | ProgressEvent::Step { .. }
            | ProgressEvent::Finished
            | ProgressEvent::Cancelled,
        )
        | None => panic!("message failed attendu"),
    }
}

fn assert_profile_keeps_unwind() {
    let root = workspace_root();
    for relative in ["Cargo.toml", "apps/desktop/src-tauri/Cargo.toml"] {
        assert_no_panic_abort(&root.join(relative));
    }
    let crates = root.join("crates");
    for entry in fs::read_dir(&crates).expect("crates") {
        let path = entry.expect("entrée").path().join("Cargo.toml");
        if path.is_file() {
            assert_no_panic_abort(&path);
        }
    }
    let config = root.join(".cargo/config.toml");
    if config.is_file() {
        assert_no_panic_abort(&config);
    }
    let caught = std::panic::catch_unwind(AssertUnwindSafe(|| panic!("unwind")));
    assert!(
        caught.is_err(),
        "panic = unwind laisse catch_unwind fonctionner"
    );
}

fn assert_no_panic_abort(path: &Path) {
    let text = fs::read_to_string(path).expect("lecture");
    assert!(
        !text.contains("panic = \"abort\"") && !text.contains("panic=abort"),
        "{} garde panic = unwind",
        path.display()
    );
}

fn declares_tokio(manifest: &str) -> bool {
    manifest.lines().any(|line| {
        let trimmed = line.trim();
        !trimmed.starts_with('#') && trimmed.starts_with("tokio")
    })
}

fn workspace_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn log_buffer() -> Arc<Mutex<Vec<u8>>> {
    static CELL: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();
    static START: Once = Once::new();
    let buffer = CELL
        .get_or_init(|| Arc::new(Mutex::new(Vec::new())))
        .clone();
    START.call_once(|| {
        let subscriber = tracing_subscriber::fmt()
            .with_writer(SharedWriter(Arc::clone(&buffer)))
            .finish();
        let _installed = tracing::subscriber::set_global_default(subscriber);
    });
    buffer
}

#[derive(Clone)]
struct SharedWriter(Arc<Mutex<Vec<u8>>>);

struct Buf(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Buf {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        locked(&self.0).extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for SharedWriter {
    type Writer = Buf;

    fn make_writer(&'a self) -> Self::Writer {
        Buf(Arc::clone(&self.0))
    }
}

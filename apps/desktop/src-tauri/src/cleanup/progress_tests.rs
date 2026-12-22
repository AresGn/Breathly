//! La progression arrive par élément, sans chemin, puis un seul message terminal (ADR 0015).

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, SystemTime};

use breathly_disk::SelectedItem;
use breathly_platform::fake::{FakeOpenFiles, FixedStandardPaths, FolderTrash};
use breathly_rules::parse_cleanup_rules;
use serde_json::{Value, json};
use tauri::Manager;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::test::mock_builder;

use super::{CleanupPlaces, CleanupRuntime, start_cleanup};
use crate::purge::PurgeRuntime;

const RULE: &str = r#"[[rule]]
id = "demo-cache"
name.fr = "Cache"
name.en = "Cache"
explain.fr = "Fichiers recréés automatiquement."
explain.en = "Files that are re-created automatically."
risk = "safe"
os = ["linux", "windows"]
kind = "folder"
paths.linux = ["~/.cache/demo"]
paths.windows = ["%LOCALAPPDATA%/demo"]
"#;

fn selected(root: &Path, name: &str) -> SelectedItem {
    fs::write(root.join(name), "contenu").expect("fichier");
    SelectedItem {
        rule: parse_cleanup_rules(RULE).expect("règle").remove(0),
        roots: vec![root.to_path_buf()],
        path: root.join(name),
    }
}

#[test]
fn progress_counts_the_items_then_ends_once() {
    let sandbox = tempfile::tempdir().expect("dossier");
    let cache = sandbox.path().join("home/.cache/demo");
    fs::create_dir_all(&cache).expect("cache");
    let runtime = CleanupRuntime::new(CleanupPlaces {
        paths: Arc::new(FixedStandardPaths::under(sandbox.path())),
        open_files: Arc::new(FakeOpenFiles::new()),
        trash: Arc::new(FolderTrash::new(sandbox.path().join("trash"))),
        state_dir: sandbox.path().join("state"),
    });
    let items = vec![selected(&cache, "a.bin"), selected(&cache, "b.bin")];
    let issued = runtime
        .confirmations()
        .issue(items, SystemTime::now())
        .expect("jeton");
    let app = crate::prepare_with(mock_builder(), PurgeRuntime::closed(), runtime)
        .build(tauri::generate_context!())
        .expect("application de test");

    let (sender, events) = channel();
    let on_progress = Channel::new(move |body| {
        if let InvokeResponseBody::Json(text) = body {
            sender.send(text).expect("le test écoute");
        }
        Ok(())
    });
    let token = issued.confirmation.as_str().to_owned(); // secret-scan: allow — jeton de confirmation, pas un secret
    start_cleanup(app.app_handle().clone(), token, on_progress).expect("lancement");

    let mut seen: Vec<Value> = Vec::new();
    while let Ok(text) = events.recv_timeout(Duration::from_secs(10)) {
        seen.push(serde_json::from_str(&text).expect("json"));
    }
    let last_step =
        json!({ "kind": "step", "done": 2, "total": 2, "step": "progress.cleanup.items" });
    assert_eq!(seen.first(), Some(&json!({ "kind": "started" })));
    assert_eq!(seen.last(), Some(&json!({ "kind": "finished" })));
    assert_eq!(seen.iter().rev().nth(1), Some(&last_step));
}

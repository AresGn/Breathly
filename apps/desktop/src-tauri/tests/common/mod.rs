//! Banc des commandes de nettoyage : une application de test sur un dossier temporaire et une fausse corbeille.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use breathly_desktop_lib::{CleanupPlaces, CleanupRuntime, PurgeRuntime, prepare_with};
use breathly_disk::SelectedItem;
use breathly_platform::fake::{FakeOpenFiles, FixedStandardPaths, FolderTrash};
use breathly_platform::{PlatformError, TrashItem, TrashItemId, TrashProvider};
use breathly_rules::{Rule, parse_cleanup_rules};
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;
use tauri::{Manager, WebviewWindow, WebviewWindowBuilder};
use tempfile::TempDir;

pub const WAIT: Duration = Duration::from_secs(10);

/// Corbeille qui signale chaque envoi et attend l'accord du test : l'ordre des étapes est donc certain.
struct GatedTrash {
    inner: Arc<FolderTrash>,
    entered: Mutex<Sender<()>>,
    released: Mutex<Receiver<()>>,
}

/// L'autre côté de [`GatedTrash`]. Sans accord (le test lâche `release`), l'envoi panique.
pub struct Gate {
    pub entered: Receiver<()>,
    pub release: Sender<()>,
}

impl TrashProvider for GatedTrash {
    fn send(&self, path: &Path) -> Result<TrashItemId, PlatformError> {
        let entered = self.entered.lock().unwrap_or_else(PoisonError::into_inner);
        entered.send(()).expect("le test écoute");
        let released = self.released.lock().unwrap_or_else(PoisonError::into_inner);
        released.recv().expect("envoi interrompu par le test");
        self.inner.send(path)
    }

    fn list(&self) -> Result<Vec<TrashItem>, PlatformError> {
        self.inner.list()
    }

    fn restore(&self, items: &[TrashItemId]) -> Result<(), PlatformError> {
        self.inner.restore(items)
    }

    fn purge(&self, items: &[TrashItemId]) -> Result<(), PlatformError> {
        self.inner.purge(items)
    }
}

pub struct Bench {
    pub sandbox: TempDir,
    pub app: tauri::App<MockRuntime>,
    pub window: WebviewWindow<MockRuntime>,
    pub gate: Gate,
    pub trash: Arc<FolderTrash>,
}

impl Bench {
    pub fn new() -> Self {
        let sandbox = tempfile::tempdir().expect("dossier");
        let root = sandbox.path();
        fs::create_dir_all(root.join("home/.cache/demo")).expect("cache");
        fs::create_dir(root.join("trash")).expect("corbeille");
        let (entered_tx, entered) = channel();
        let (release, released_rx) = channel();
        let folder = Arc::new(FolderTrash::new(root.join("trash")));
        let trash = GatedTrash {
            inner: Arc::clone(&folder),
            entered: Mutex::new(entered_tx),
            released: Mutex::new(released_rx),
        };
        let runtime = CleanupRuntime::new(CleanupPlaces {
            paths: Arc::new(FixedStandardPaths::under(root)),
            open_files: Arc::new(FakeOpenFiles::new()),
            trash: Arc::new(trash),
            state_dir: root.join("state"),
        });
        let (app, window) = open_app(runtime);
        Self {
            sandbox,
            app,
            window,
            gate: Gate { entered, release },
            trash: folder,
        }
    }

    pub fn file(&self, name: &str) -> PathBuf {
        let path = self.sandbox.path().join("home/.cache/demo").join(name);
        fs::write(&path, "contenu").expect("fichier");
        path
    }

    /// Le jeton que `simulate_cleanup` (ticket #87) rendrait pour ces éléments.
    pub fn token(&self, items: &[(&str, &Path)]) -> String {
        issue(&self.app, items)
    }

    pub fn call(&self, command: &str, body: Value) -> Result<Value, Value> {
        call(&self.window, command, body)
    }

    pub fn start(&self, token: &str) -> Result<Value, Value> {
        let body = json!({ "token": token, "onProgress": "__CHANNEL__:7" });
        self.call("start_cleanup", body)
    }

    pub fn wait_for_entry(&self) {
        self.gate
            .entered
            .recv_timeout(WAIT)
            .expect("envoi commencé");
    }

    pub fn release(&self) {
        self.gate.release.send(()).expect("la corbeille écoute");
    }

    /// Le résumé, dès que la tâche est terminée.
    pub fn result(&self, id: &Value) -> Value {
        let deadline = std::time::Instant::now() + WAIT;
        loop {
            match self.call("get_task_result", json!({ "taskId": id })) {
                Ok(result) => return result,
                Err(error) => assert_eq!(error["code"], "tasks.still_running"),
            }
            assert!(std::time::Instant::now() < deadline, "tâche trop longue");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

pub fn open_app(runtime: CleanupRuntime) -> (tauri::App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let app = prepare_with(mock_builder(), PurgeRuntime::closed(), runtime)
        .build(tauri::generate_context!())
        .expect("application de test");
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("fenêtre main");
    (app, window)
}

pub fn issue(app: &tauri::App<MockRuntime>, items: &[(&str, &Path)]) -> String {
    let selection = items
        .iter()
        .map(|(risk, path)| SelectedItem {
            rule: rule(risk),
            roots: vec![path.parent().expect("parent").to_path_buf()],
            path: path.to_path_buf(),
        })
        .collect();
    let issued = app
        .state::<CleanupRuntime>()
        .confirmations()
        .issue(selection, SystemTime::now())
        .expect("jeton");
    issued.confirmation.as_str().to_owned()
}

pub fn call(
    window: &WebviewWindow<MockRuntime>,
    command: &str,
    body: Value,
) -> Result<Value, Value> {
    let request = InvokeRequest {
        cmd: command.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: window.url().expect("url locale"),
        body: InvokeBody::Json(body),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    match get_ipc_response(window, request)? {
        InvokeResponseBody::Json(text) => Ok(serde_json::from_str(&text).expect("json")),
        InvokeResponseBody::Raw(_) => panic!("réponse binaire inattendue"),
    }
}

fn rule(risk: &str) -> Rule {
    let source = format!(
        r#"[[rule]]
id = "demo-cache"
name.fr = "Cache de démonstration"
name.en = "Demo cache"
explain.fr = "Fichiers recréés automatiquement."
explain.en = "Files that are re-created automatically."
risk = "{risk}"
os = ["linux", "windows"]
kind = "folder"
paths.linux = ["~/.cache/demo"]
paths.windows = ["%LOCALAPPDATA%/demo"]
"#
    );
    parse_cleanup_rules(&source).expect("règle").remove(0)
}

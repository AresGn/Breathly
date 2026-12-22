//! `preview_purge_trash` et `purge_trash` : identifiants et jeton, jamais un chemin (SEC3, US-037).

#![allow(
    clippy::expect_used,
    reason = "helpers hors #[test] : clippy n'applique allow-expect-in-tests qu'aux corps de test"
)]
#![allow(
    clippy::default_trait_access,
    reason = "types Tauri (WebviewUrl, HeaderMap) : Default::default suffit dans les tests"
)]

use std::path::Path;
use std::sync::Arc;

use breathly_desktop_lib::{CleanupRuntime, PurgeRuntime, prepare_with};
use breathly_platform::fake::MemoryTrash;
use breathly_platform::{ByteSize, TrashProvider};
use serde_json::Value;
use tauri::WebviewWindowBuilder;
use tauri::ipc::CallbackFn;
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;

const REPORT: &str = "/fake/home/rapport.odt";
const PHOTO: &str = "/fake/home/photo.jpg";

struct Session {
    window: tauri::WebviewWindow<MockRuntime>,
}

fn session(trash: &Arc<MemoryTrash>, history: &Path) -> (tauri::App<MockRuntime>, Session) {
    let concrete = Arc::clone(trash);
    let shared: Arc<dyn TrashProvider> = concrete;
    let runtime = PurgeRuntime::new(shared, history.join("history.jsonl"));
    let app = prepare_with(mock_builder(), runtime, CleanupRuntime::closed())
        .build(tauri::generate_context!())
        .expect("application de test");
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("fenêtre main");
    (app, Session { window })
}

impl Session {
    fn invoke(&self, command: &str, body: Value) -> Result<Value, Value> {
        let request = InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: self.window.url().expect("url locale"),
            body: tauri::ipc::InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        };
        match get_ipc_response(&self.window, request) {
            Ok(tauri::ipc::InvokeResponseBody::Json(text)) => {
                Ok(serde_json::from_str(&text).expect("json"))
            }
            Ok(body) => panic!("réponse inattendue : {body:?}"),
            Err(error) => Err(error),
        }
    }
}

fn filled(files: &[(&str, u64)]) -> Arc<MemoryTrash> {
    let trash = Arc::new(MemoryTrash::new());
    for (path, size) in files {
        trash.add_file(*path, ByteSize::from_bytes(*size));
        trash.send(Path::new(path)).expect("envoi");
    }
    trash
}

#[test]
fn preview_then_purge_only_the_confirmed_items() {
    let root = tempfile::tempdir().expect("dossier");
    let trash = filled(&[(REPORT, 10), (PHOTO, 25)]);
    let (app, session) = session(&trash, root.path());
    let preview = session
        .invoke("preview_purge_trash", serde_json::json!({}))
        .expect("aperçu");
    assert_eq!(preview["count"], 2);
    assert_eq!(preview["sizeBytes"], 35);
    assert!(!preview.to_string().contains("/fake"));
    let report = preview["items"]
        .as_array()
        .expect("liste")
        .iter()
        .find(|item| item["name"] == "rapport.odt")
        .expect("rapport")
        .clone();
    assert_eq!(report["sizeBytes"], 10);

    let purged = session
        .invoke(
            "purge_trash",
            serde_json::json!({ "items": [report["id"]], "token": preview["token"] }),
        )
        .expect("vidage");
    assert_eq!(purged["freedBytes"], 10);
    assert_eq!(purged["count"], 1);
    assert_eq!(trash.list().expect("liste").len(), 1);

    let replay = session
        .invoke(
            "purge_trash",
            serde_json::json!({ "items": [report["id"]], "token": preview["token"] }),
        )
        .expect_err("jeton déjà utilisé");
    assert_eq!(replay["code"], "clean.token_used");
    drop(app);
}

#[test]
fn a_path_is_not_an_item_id_and_purges_nothing() {
    let root = tempfile::tempdir().expect("dossier");
    let trash = filled(&[(REPORT, 10)]);
    let (app, session) = session(&trash, root.path());
    let preview = session
        .invoke("preview_purge_trash", serde_json::json!({}))
        .expect("aperçu");
    let error = session
        .invoke(
            "purge_trash",
            serde_json::json!({ "items": ["/fake/home/secret"], "token": preview["token"] }),
        )
        .expect_err("un chemin n'est pas un identifiant");
    assert_eq!(error["code"], "clean.purge_mismatch");
    assert!(!error.to_string().contains("secret"));
    assert_eq!(trash.list().expect("liste").len(), 1);
    drop(app);
}

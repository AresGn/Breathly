//! `cancel_task` : identifiant seul, erreur typée si l'identifiant est inconnu (SEC3).

#![allow(
    clippy::expect_used,
    reason = "helpers hors #[test] : clippy n'applique allow-expect-in-tests qu'aux corps de test"
)]
#![allow(
    clippy::default_trait_access,
    reason = "types Tauri (WebviewUrl, HeaderMap) : Default::default suffit dans les tests"
)]

use serde_json::Value;
use tauri::WebviewWindowBuilder;
use tauri::ipc::CallbackFn;
use tauri::test::{INVOKE_KEY, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;

fn invoke(body: Value) -> Result<tauri::ipc::InvokeResponseBody, Value> {
    let app = breathly_desktop_lib::prepare(mock_builder())
        .build(tauri::generate_context!())
        .expect("application de test");
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("fenêtre main");
    let origin = window.url().expect("url locale de la fenêtre");
    let request = InvokeRequest {
        cmd: "cancel_task".into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: origin,
        body: tauri::ipc::InvokeBody::Json(body),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    get_ipc_response(&window, request)
}

#[test]
fn unknown_task_id_returns_the_typed_error() {
    let error = invoke(serde_json::json!({"taskId": 41})).expect_err("identifiant inconnu");
    assert_eq!(error["code"], "tasks.unknown_id");
    assert_eq!(error["key"], "errors.tasks.unknown_id");
    assert_eq!(error["params"]["id"], "41");
}

#[test]
fn a_path_is_not_a_task_id() {
    let error = invoke(serde_json::json!({"taskId": "/home/personne/secret"}))
        .expect_err("un chemin n'est pas un identifiant");
    assert!(error.get("code").is_none());
}

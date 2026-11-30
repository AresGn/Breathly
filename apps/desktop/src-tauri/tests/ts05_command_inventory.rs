//! TS-05 : inventaire des commandes Tauri (SEC3, ADR 0014).
//!
//! Contrôles de fichiers + appels `tauri::test` depuis l'origine locale du test.
//! Les appels IPC passent par le même `breathly_invoke_handler!` que `run`.

#![allow(
    clippy::expect_used,
    reason = "helpers hors #[test] : clippy n'applique allow-expect-in-tests qu'aux corps de test"
)]
#![allow(
    clippy::default_trait_access,
    reason = "types Tauri (WebviewUrl, HeaderMap) : Default::default suffit dans les tests"
)]

use std::fs;
use std::path::PathBuf;

use breathly_desktop_lib::COMMANDS;
use serde_json::Value;
use tauri::WebviewWindowBuilder;
use tauri::ipc::CallbackFn;
use tauri::test::{INVOKE_KEY, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn local_origin() -> tauri::Url {
    // Sous Linux / macOS l'origine de l'app est `tauri://localhost` (ADR 0014, essai 2026-10-18).
    "tauri://localhost".parse().expect("origine locale de test")
}

fn capability() -> Value {
    let path = manifest_dir().join("capabilities/main.json");
    let raw = fs::read_to_string(&path).expect("capabilities/main.json");
    serde_json::from_str(&raw).expect("JSON capacité")
}

fn allow_permission(command: &str) -> String {
    format!("allow-{}", command.replace('_', "-"))
}

fn handler_commands_from_registration() -> Vec<String> {
    let src = fs::read_to_string(manifest_dir().join("src/invoke_handler.rs")).expect("handler");
    let start = src
        .find("generate_handler![")
        .expect("generate_handler! dans invoke_handler.rs");
    let after = &src[start + "generate_handler![".len()..];
    let end = after.find(']').expect("fin de generate_handler!");
    after[..end]
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .flat_map(|line| line.split(','))
        .map(str::trim)
        .filter(|name| !name.is_empty() && !name.starts_with("//"))
        .map(str::to_owned)
        .collect()
}

fn freeze_prototype_enabled() -> bool {
    let raw = fs::read_to_string(manifest_dir().join("tauri.conf.json")).expect("conf");
    let conf: Value = serde_json::from_str(&raw).expect("JSON conf");
    conf["app"]["security"]["freezePrototype"]
        .as_bool()
        .expect("freezePrototype bool")
}

/// Même enregistrement que `breathly_desktop_lib::run` (`breathly_invoke_handler!`).
fn build_test_app() -> tauri::App<tauri::test::MockRuntime> {
    assert!(
        freeze_prototype_enabled(),
        "freezePrototype doit rester true pendant TS-05 (essai invoke, ticket #34)"
    );
    mock_builder()
        .invoke_handler(breathly_desktop_lib::breathly_invoke_handler!())
        .build(tauri::generate_context!())
        .expect("application de test")
}

fn invoke(command: &str) -> Result<tauri::ipc::InvokeResponseBody, serde_json::Value> {
    let app = build_test_app();
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("fenêtre main");
    let request = InvokeRequest {
        cmd: command.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: local_origin(),
        body: tauri::ipc::InvokeBody::default(),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    get_ipc_response(&window, request)
}

#[test]
fn only_one_capability_file_named_main() {
    let dir = manifest_dir().join("capabilities");
    let mut files: Vec<String> = fs::read_dir(&dir)
        .expect("capabilities/")
        .map(|entry| {
            entry
                .expect("entrée")
                .file_name()
                .into_string()
                .expect("nom utf-8")
        })
        .collect();
    files.sort();
    assert_eq!(
        files,
        vec!["main.json".to_owned()],
        "un seul fichier de capacité"
    );
    let cap = capability();
    assert_eq!(cap["identifier"], "main");
    assert_eq!(cap["windows"], serde_json::json!(["main"]));
    assert!(cap.get("remote").is_none(), "aucune section remote");
}

#[test]
fn only_one_window_labeled_main_in_config() {
    let raw = fs::read_to_string(manifest_dir().join("tauri.conf.json")).expect("conf");
    let conf: Value = serde_json::from_str(&raw).expect("JSON conf");
    let windows = conf["app"]["windows"].as_array().expect("windows");
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0]["label"], "main");
}

#[test]
fn commands_capability_and_handler_match() {
    let cap = capability();
    let permissions = cap["permissions"].as_array().expect("permissions");
    let allowed: Vec<&str> = permissions
        .iter()
        .filter_map(Value::as_str)
        .filter(|permission| permission.starts_with("allow-"))
        .collect();

    let expected: Vec<String> = COMMANDS.iter().map(|name| allow_permission(name)).collect();
    assert_eq!(
        allowed,
        expected.iter().map(String::as_str).collect::<Vec<_>>(),
        "chaque COMMANDS a exactement allow-<tirets> dans main.json"
    );

    let handler = handler_commands_from_registration();
    let listed: Vec<String> = COMMANDS.iter().map(|name| (*name).to_owned()).collect();
    assert_eq!(
        handler, listed,
        "breathly_invoke_handler! doit lister exactement COMMANDS"
    );
}

#[test]
fn no_permission_names_a_command_absent_from_the_list() {
    let cap = capability();
    let permissions = cap["permissions"].as_array().expect("permissions");
    for permission in permissions.iter().filter_map(Value::as_str) {
        let Some(rest) = permission.strip_prefix("allow-") else {
            continue;
        };
        let snake = rest.replace('-', "_");
        assert!(
            COMMANDS.contains(&snake.as_str()),
            "permission {permission} sans commande dans COMMANDS"
        );
    }
}

#[test]
fn each_listed_command_is_accepted_from_local_origin() {
    for command in COMMANDS {
        let result = invoke(command);
        assert!(
            result.is_ok(),
            "commande listée refusée : {command} → {result:?}"
        );
    }
}

#[test]
fn unknown_command_is_rejected() {
    let result = invoke("pas_dans_la_liste");
    let err = result.expect_err("commande absente doit être refusée");
    let message = format!("{err}");
    // Hors manifeste (runtime de test) : « Command <nom> not found ».
    assert!(
        message.contains("pas_dans_la_liste") && message.contains("not found"),
        "refus attendu pour la commande absente, reçu : {message}"
    );
}

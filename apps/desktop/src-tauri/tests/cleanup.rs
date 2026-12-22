//! `start_cleanup`, `stop_cleanup` et `get_task_result` : jeton, progression, arrêt et résumé (US-030, US-036). Dossier
//! temporaire et fausse corbeille : rien ne touche aux vrais dossiers.

#![allow(
    clippy::expect_used,
    reason = "helpers hors #[test] : clippy n'applique allow-expect-in-tests qu'aux corps de test"
)]
#![allow(
    clippy::default_trait_access,
    reason = "types Tauri (WebviewUrl, HeaderMap) : Default::default suffit dans les tests"
)]

use std::fs;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant, SystemTime};

use breathly_desktop_lib::CleanupRuntime;
use breathly_platform::fake::TrashMood;
use serde_json::{Value, json};
use tauri::Manager;

mod common;
use common::{Bench, WAIT, call, issue, open_app};

fn outcomes(result: &Value) -> Vec<Value> {
    let items = result["items"].as_array().expect("liste");
    items.iter().map(|item| item["outcome"].clone()).collect()
}

#[test]
fn the_summary_has_two_distinct_figures_and_no_path() {
    let bench = Bench::new();
    let (cache, review) = (bench.file("cache.bin"), bench.file("review.odt"));
    fs::write(&cache, "un cache plus gros").expect("fichier");
    let token = bench.token(&[("safe", &cache), ("review", &review)]); // secret-scan: allow — jeton de confirmation, pas un secret
    let id = bench.start(&token).expect("lancement");
    bench.wait_for_entry();
    bench.release();
    let result = bench.result(&id);
    assert_eq!(result["kind"], "cleanup");
    assert_eq!(result["end"], "completed");
    assert_eq!(result["freedBytes"], 18);
    assert_eq!(result["trashedBytes"], 7);
    assert!(!cache.exists() && !review.exists());
    let sandbox = bench.sandbox.path().to_string_lossy().into_owned();
    assert!(
        !result.to_string().contains(&sandbox),
        "aucun chemin (SEC3)"
    );
}

#[test]
fn the_summary_tells_deleted_skipped_and_failed_items_apart() {
    let bench = Bench::new();
    let (cache, gone) = (bench.file("cache.bin"), bench.file("gone.bin"));
    let token = bench.token(&[("safe", &cache), ("safe", &gone)]); // secret-scan: allow — jeton de confirmation, pas un secret
    fs::remove_file(&gone).expect("déjà parti");
    let id = bench.start(&token).expect("lancement");
    let result = bench.result(&id);
    assert_eq!(result["end"], "completed_with_errors");
    let expected = [
        json!({ "kind": "deleted", "destination": "permanent", "sizeBytes": 7 }),
        json!({ "kind": "skipped", "reason": {
            "code": "guard.path_unresolvable",
            "key": "errors.guard.path_unresolvable"
        } }),
    ];
    assert_eq!(outcomes(&result), expected);
}

#[test]
fn an_invalid_or_used_token_changes_nothing() {
    let bench = Bench::new();
    let kept = bench.file("kept.bin");
    let token = bench.token(&[("safe", &kept)]); // secret-scan: allow — jeton de confirmation, pas un secret
    let forged = "0".repeat(token.len());
    let error = bench.start(&forged).expect_err("jeton inventé");
    assert_eq!(error["code"], "clean.token_invalid");
    assert!(kept.exists());

    let id = start_when_free(&bench, &token);
    assert_eq!(bench.result(&id)["end"], "completed");
    let again = bench.file("kept.bin");
    let error = start_until_not_busy(&bench, &token).expect_err("jeton déjà utilisé");
    assert_eq!(error["code"], "clean.token_used");
    assert!(again.exists());
}

/// Le fil lancé pour un jeton refusé peut finir juste après la réponse.
fn start_until_not_busy(bench: &Bench, token: &str) -> Result<Value, Value> {
    let deadline = Instant::now() + WAIT;
    loop {
        let answer = bench.start(token);
        let is_busy = matches!(&answer, Err(error) if error["code"] == "tasks.already_running");
        if !is_busy || Instant::now() > deadline {
            return answer;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn start_when_free(bench: &Bench, token: &str) -> Value {
    start_until_not_busy(bench, token).expect("lancement")
}

#[test]
fn a_stop_ends_the_current_item_and_counts_the_others() {
    let bench = Bench::new();
    let items = [
        bench.file("a.odt"),
        bench.file("b.odt"),
        bench.file("c.odt"),
    ];
    let token = bench.token(&items.each_ref().map(|item| ("review", item.as_path()))); // secret-scan: allow — jeton de confirmation, pas un secret
    let id = bench.start(&token).expect("lancement");
    bench.wait_for_entry();
    let running = bench
        .call("get_task_result", json!({ "taskId": id }))
        .expect_err("pas encore de résultat");
    assert_eq!(running["code"], "tasks.still_running");
    bench
        .call("stop_cleanup", json!({ "taskId": id }))
        .expect("arrêt");
    bench.release();
    let result = bench.result(&id);
    assert_eq!(result["end"], "stopped");
    assert_eq!(
        (&result["processed"], &result["untouched"]),
        (&json!(1), &json!(2))
    );
    assert_eq!(result["items"][1]["outcome"]["kind"], "untouched");
    assert_eq!(items.map(|item| item.exists()), [false, true, true]);
    let late = bench
        .call("stop_cleanup", json!({ "taskId": id }))
        .expect_err("déjà terminé");
    assert_eq!(late["code"], "tasks.not_running");
}

#[test]
fn a_refused_item_is_reported_as_failed_and_stays() {
    let bench = Bench::new();
    let review = bench.file("review.odt");
    bench.trash.set_mood(TrashMood::Refuses);
    let id = bench
        .start(&bench.token(&[("review", &review)]))
        .expect("lancement");
    bench.wait_for_entry();
    bench.release();
    let result = bench.result(&id);
    assert_eq!(outcomes(&result)[0]["kind"], "failed");
    assert_eq!(
        outcomes(&result)[0]["reason"]["code"],
        "platform.action_trash_refused"
    );
    assert_eq!(result["trashedBytes"], 0);
    assert!(review.exists());
}

#[test]
fn a_second_cleanup_is_refused_and_keeps_its_token() {
    let bench = Bench::new();
    let (first, second) = (bench.file("first.odt"), bench.file("second.bin"));
    let first_token = bench.token(&[("review", &first)]); // secret-scan: allow — jeton de confirmation, pas un secret
    let second_token = bench.token(&[("safe", &second)]); // secret-scan: allow — jeton de confirmation, pas un secret
    let id = bench.start(&first_token).expect("lancement");
    bench.wait_for_entry();
    let error = bench.start(&second_token).expect_err("déjà en cours");
    assert_eq!(error["code"], "tasks.already_running");
    assert!(second.exists());
    bench.release();
    bench.result(&id);
    let id = bench
        .start(&second_token)
        .expect("le jeton est resté valable");
    assert_eq!(bench.result(&id)["freedBytes"], 7);
}

#[test]
fn a_crash_keeps_the_figures_of_what_was_done() {
    let mut bench = Bench::new();
    let (cache, review) = (bench.file("cache.bin"), bench.file("review.odt"));
    let next = bench.file("next.bin");
    let token = bench.token(&[("safe", &cache), ("review", &review), ("safe", &next)]); // secret-scan: allow — jeton de confirmation, pas un secret
    let id = bench.start(&token).expect("lancement");
    bench.wait_for_entry();
    bench.gate.release = channel().0;
    let result = bench.result(&id);
    assert_eq!(result["end"], "interrupted");
    assert_eq!(result["freedBytes"], 7);
    assert_eq!(result["items"][1]["outcome"]["kind"], "uncertain");
    assert_eq!(result["items"][2]["outcome"]["kind"], "untouched");
    assert!(next.exists());
}

#[test]
fn without_a_state_folder_nothing_starts_and_the_token_stays_valid() {
    let sandbox = tempfile::tempdir().expect("dossier");
    let kept = sandbox.path().join("kept.bin");
    fs::write(&kept, "contenu").expect("fichier");
    let (app, window) = open_app(CleanupRuntime::closed());
    let token = issue(&app, &[("safe", &kept)]);
    let body = json!({ "token": token, "onProgress": "__CHANNEL__:7" });
    let error = call(&window, "start_cleanup", body).expect_err("aucun historique possible");
    assert_eq!(error["code"], "clean.history_unwritable");
    assert!(kept.exists());
    let parsed = breathly_disk::ConfirmationToken::parse(&token).expect("jeton");
    let store = app.state::<CleanupRuntime>();
    assert!(
        store
            .confirmations()
            .consume(&parsed, SystemTime::now())
            .is_ok()
    );
}

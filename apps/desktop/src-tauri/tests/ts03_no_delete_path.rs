//! TS-03 (socle) : une commande ne reçoit jamais un chemin à supprimer (SEC3, ADR 0014).
//!
//! L'exception unique est `set_settings` (liste d'exclusion). Le test complet des signatures
//! arrive avec le contrat d'analyse du disque ; ici on fige la règle et le type visible.

use std::fs;

use breathly_desktop_lib::{COMMANDS, PATH_BEARING_COMMANDS};

#[test]
fn only_set_settings_may_bear_a_raw_path() {
    assert_eq!(PATH_BEARING_COMMANDS, &["set_settings"]);
}

#[test]
fn listed_commands_are_not_path_bearing_unless_excepted() {
    for command in COMMANDS {
        let allowed = PATH_BEARING_COMMANDS.contains(command);
        if *command == "set_settings" {
            assert!(allowed, "set_settings doit rester l'exception TS-03");
            continue;
        }
        assert!(!allowed, "{command} ne doit pas recevoir de chemin (SEC3)");
    }
}

#[test]
fn exclusion_path_type_is_the_visible_path_input() {
    let src = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/path_input.rs"))
        .expect("path_input.rs");
    assert!(
        src.contains("pub struct ExclusionPath"),
        "ExclusionPath doit rester le type rare pour un chemin brut"
    );
    assert!(
        src.contains("set_settings"),
        "le commentaire d'exception doit nommer set_settings"
    );
}

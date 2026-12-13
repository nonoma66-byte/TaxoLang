//! Integrationstests für `taxo add-image` und `taxo --help`.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

fn taxo_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_taxo"))
}

fn make_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Systemzeit sollte nach UNIX_EPOCH liegen")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "taxo_cli_add_image_{label}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("Temporäres Testverzeichnis sollte anlegbar sein");
    dir
}

#[test]
fn cli_help_includes_subcommands_and_motto() {
    let output = taxo_bin()
        .arg("--help")
        .output()
        .expect("taxo --help sollte ausführbar sein");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout sollte UTF-8 sein");
    assert!(stdout.contains("add-image"));
    assert!(stdout.contains("developed by Gemini and an Human"));
}

#[test]
fn cli_add_image_plan_mode_is_read_only_and_supports_json() {
    let temp = make_temp_dir("plan_json");
    let doc_path = temp.join("Quercus_robur.taxo");
    let src_path = temp.join("rohfoto.JPG");
    fs::write(&doc_path, "---\nrank: species\n---\n").expect("Dokument sollte schreibbar sein");
    fs::write(&src_path, "bilddaten").expect("Quellbild sollte schreibbar sein");

    let output = taxo_bin()
        .args([
            "add-image",
            doc_path.to_str().unwrap(),
            src_path.to_str().unwrap(),
            "--suffix",
            "habitus",
            "--author",
            "Sven",
            "--license",
            "CC-BY-SA 4.0",
            "--format",
            "json",
        ])
        .output()
        .expect("taxo add-image sollte ausführbar sein");

    assert!(
        output.status.success(),
        "Erwartete Exit-Code 0, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("stdout sollte UTF-8 sein");
    let json: Value = serde_json::from_str(&stdout).expect("stdout sollte gültiges JSON sein");
    assert_eq!(json["target_file_name"], "Quercus_robur.habitus.jpg");
    assert_eq!(json["media_key"], "habitus");
    assert!(
        json["yaml_snippet"]
            .as_str()
            .unwrap()
            .contains("author: \"Sven\"")
    );

    // Im Plan-Modus wurde die Zieldatei nicht angelegt.
    assert!(!temp.join("Quercus_robur.habitus.jpg").exists());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Plan-Modus"));

    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn cli_add_image_copies_moves_and_warns_on_unlisted_profile_suffix() {
    let temp = make_temp_dir("copy_move");
    let doc_path = temp.join("Quercus_robur.taxo");
    let src1 = temp.join("foto1.png");
    let src2 = temp.join("foto2.webp");
    fs::write(&doc_path, "---\nrank: species\n---\n").expect("Dokument sollte schreibbar sein");
    fs::write(&src1, "png-daten").expect("foto1 sollte schreibbar sein");
    fs::write(&src2, "webp-daten").expect("foto2 sollte schreibbar sein");

    // 1. Erstes Bild kopieren (Suffix "exotisch" erzeugt Profil-Warnung, bricht aber nicht ab).
    let copy_out = taxo_bin()
        .args([
            "add-image",
            doc_path.to_str().unwrap(),
            src1.to_str().unwrap(),
            "-s",
            "exotisch",
            "--copy",
        ])
        .output()
        .expect("add-image --copy sollte ausführbar sein");

    assert!(copy_out.status.success());
    assert!(temp.join("Quercus_robur.exotisch.png").is_file());
    assert!(src1.is_file());
    let copy_stderr = String::from_utf8_lossy(&copy_out.stderr);
    assert!(copy_stderr.contains("Warnung: Suffix 'exotisch'"));
    let copy_stdout = String::from_utf8_lossy(&copy_out.stdout);
    assert!(copy_stdout.contains("media:\n  exotisch:\n"));

    // 2. Zweites Bild mit demselben Suffix verschieben -> erhält automatisch Nummer 1.
    let move_out = taxo_bin()
        .args([
            "add-image",
            doc_path.to_str().unwrap(),
            src2.to_str().unwrap(),
            "-s",
            "exotisch",
            "--move",
        ])
        .output()
        .expect("add-image --move sollte ausführbar sein");

    assert!(move_out.status.success());
    assert!(temp.join("Quercus_robur.exotisch.1.webp").is_file());
    assert!(!src2.exists());
    let move_stdout = String::from_utf8_lossy(&move_out.stdout);
    assert!(move_stdout.contains("media:\n  exotisch.1:\n"));

    let _ = fs::remove_dir_all(&temp);
}

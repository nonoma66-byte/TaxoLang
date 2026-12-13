//! Integrationstests für `taxo tree <ordner> [--format ascii|json|mermaid] [--profile <pfad>]`.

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
        "taxo_cli_tree_{label}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("Temporäres Testverzeichnis sollte anlegbar sein");
    dir
}

#[test]
fn cli_tree_renders_examples_directory() {
    let output = taxo_bin()
        .args(["tree", "examples"])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");

    assert!(
        output.status.success(),
        "Erwartete Exit-Code 0, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());

    let stdout = String::from_utf8(output.stdout).expect("stdout sollte gültiges UTF-8 sein");
    assert!(stdout.contains("Quercus [?]"));
    assert!(stdout.contains("Quercus robur"));
    assert!(stdout.contains("Haemanthus albiflos"));
    assert!(stdout.contains("Garam Masala"));
    assert!(stdout.contains("Olivenoel nativ extra"));
}

#[test]
fn cli_tree_renders_examples_directory_as_graph_json() {
    let output = taxo_bin()
        .args(["tree", "examples", "--format", "json"])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");

    assert!(
        output.status.success(),
        "Erwartete Exit-Code 0, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());

    let stdout = String::from_utf8(output.stdout).expect("stdout sollte gültiges UTF-8 sein");
    let json: Value = serde_json::from_str(&stdout).expect("stdout sollte gültiges JSON sein");

    assert_eq!(json["cycles"], serde_json::json!([]));
    let nodes = json["nodes"].as_object().expect("nodes sollte Map sein");
    assert_eq!(nodes["quercus"]["exists"], false);
    assert_eq!(nodes["quercus_robur"]["exists"], true);
    assert_eq!(
        nodes["quercus_robur"]["parents"],
        serde_json::json!(["quercus"])
    );
    // Garam Masala hat Mehrfach-Eltern, taucht aber als Knoten genau einmal auf.
    let garam_parents = nodes["garam_masala"]["parents"]
        .as_array()
        .expect("garam_masala.parents sollte Liste sein");
    assert!(garam_parents.len() > 1);
}

#[test]
fn cli_tree_renders_examples_directory_as_mermaid() {
    let output = taxo_bin()
        .args(["tree", "examples", "--format", "mermaid"])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");

    assert!(
        output.status.success(),
        "Erwartete Exit-Code 0, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());

    let stdout = String::from_utf8(output.stdout).expect("stdout sollte gültiges UTF-8 sein");
    assert!(stdout.starts_with("flowchart TD\n"));
    assert!(stdout.contains("n_quercus[\"Quercus [?]\"]"));
    assert!(stdout.contains("n_quercus_robur[\"Quercus robur\"]"));
    assert!(stdout.contains("n_quercus --> n_quercus_robur"));
}

#[test]
fn cli_tree_respects_custom_profile_file_extension() {
    let temp = make_temp_dir("custom_profile");
    let profile_path = temp.join("geo.profile.toml");
    fs::write(
        &profile_path,
        "[profile]\nname = \"GeoLang\"\nfile_extension = \".geo\"\n",
    )
    .expect("Profil-Datei sollte schreibbar sein");
    fs::write(
        temp.join("Granit.geo"),
        "---\nparent: Tiefengestein\n---\n\n== Beschreibung ==\nEin #Plutonit.\n",
    )
    .expect("Geo-Datei sollte schreibbar sein");

    let output = taxo_bin()
        .args([
            "tree",
            temp.to_str().unwrap(),
            "--format",
            "json",
            "--profile",
            profile_path.to_str().unwrap(),
        ])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");

    let _ = fs::remove_dir_all(&temp);

    assert!(
        output.status.success(),
        "Erwartete Exit-Code 0, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("stdout sollte gültiges UTF-8 sein");
    let json: Value = serde_json::from_str(&stdout).expect("stdout sollte gültiges JSON sein");
    assert_eq!(json["roots"], serde_json::json!(["tiefengestein"]));
    assert_eq!(json["nodes"]["granit"]["exists"], true);
    assert_eq!(
        json["nodes"]["tiefengestein"]["children"],
        serde_json::json!(["granit"])
    );
}

#[test]
fn cli_tree_reports_missing_directory_on_stderr() {
    let output = taxo_bin()
        .args(["tree", "ordner_existiert_nicht_12345"])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Fehler:"));
}

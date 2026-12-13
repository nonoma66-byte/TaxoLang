//! Integrationstests für `taxo init [--list] [<profil>] [-o <pfad>] [--force]`.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use taxo::profile::Profile;

fn taxo_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_taxo"))
}

fn make_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Systemzeit sollte nach UNIX_EPOCH liegen")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "taxo_cli_init_{label}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("Temporäres Testverzeichnis sollte anlegbar sein");
    dir
}

#[test]
fn cli_init_list_outputs_all_builtin_profiles() {
    let output = taxo_bin()
        .args(["init", "--list"])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let stdout = String::from_utf8(output.stdout).expect("stdout sollte gültiges UTF-8 sein");
    assert!(stdout.contains("biologie"));
    assert!(stdout.contains("warenkunde"));
    assert!(stdout.contains("screen"));
    assert!(stdout.contains("kosmos"));
}

#[test]
fn cli_init_prints_profile_to_stdout_case_insensitively() {
    let output = taxo_bin()
        .args(["init", "WARENKUNDE"])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let stdout = String::from_utf8(output.stdout).expect("stdout sollte gültiges UTF-8 sein");
    let parsed = Profile::from_toml_str(&stdout, "stdout:warenkunde")
        .expect("Ausgegebenes Profil muss gültiges TOML sein");
    assert_eq!(parsed.name, "warenkunde");
}

#[test]
fn cli_init_writes_to_directory_and_protects_existing_file_without_force() {
    let temp = make_temp_dir("write_and_protect");

    // 1. In bestehenden Ordner schreiben -> legt `.profile.toml` an.
    let first = taxo_bin()
        .args(["init", "kosmos", "-o", temp.to_str().unwrap()])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");
    assert!(
        first.status.success(),
        "Erwartete Exit-Code 0, stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );

    let dest = temp.join(".profile.toml");
    assert!(dest.is_file());
    let loaded = Profile::from_file(&dest).expect("Geschriebene Datei muss gültiges Profil sein");
    assert_eq!(loaded.name, "kosmos");

    // 2. Zweiter Versuch ohne --force darf nicht überschreiben.
    let second = taxo_bin()
        .args(["init", "screen", "-o", temp.to_str().unwrap()])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");
    assert!(!second.status.success());
    assert!(String::from_utf8_lossy(&second.stderr).contains("existiert bereits"));

    let still_kosmos =
        Profile::from_file(&dest).expect("Bestehendes Profil muss unverändert bleiben");
    assert_eq!(still_kosmos.name, "kosmos");

    // 3. Mit --force wird gezielt überschrieben.
    let third = taxo_bin()
        .args(["init", "screen", "-o", temp.to_str().unwrap(), "--force"])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");
    assert!(third.status.success());

    let now_screen = Profile::from_file(&dest).expect("Überschriebenes Profil muss gültig sein");
    assert_eq!(now_screen.name, "screen");

    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn cli_init_rejects_missing_or_unknown_profile() {
    let missing = taxo_bin()
        .args(["init"])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("--list"));

    let unknown = taxo_bin()
        .args(["init", "fantasy_profil"])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");
    assert!(!unknown.status.success());
    let stderr = String::from_utf8_lossy(&unknown.stderr);
    assert!(stderr.contains("Unbekanntes Standardprofil"));
    assert!(stderr.contains("biologie"));
}

//! Integrationstests für `taxo check` und den `"unknown"`-Medien-Fallback bei `taxo parse`.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn taxo_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_taxo"))
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "taxo_cli_check_{label}_{}_{}",
            std::process::id(),
            id
        ));
        fs::create_dir_all(&path).expect("Temporärer Ordner sollte anlegbar sein");
        Self { path }
    }

    fn create_file(&self, relative: &str, content: &str) -> PathBuf {
        let full = self.path.join(relative);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("Unterordner anlegbar");
        }
        fs::write(&full, content).expect("Datei schreibbar");
        full
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn cli_check_respects_normal_vs_strict_mode() {
    let tmp = TempDir::new("strict");
    tmp.create_file(
        "Quercus_robur.taxo",
        "---\nrank: species\n---\n\n== Beschreibung ==\nVerweis auf @Eiche{Quercus petraea}.\n",
    );
    tmp.create_file("Quercus_robur.habitus.jpg", "");

    // Normalmodus: Warnungen brechen Workflow nicht ab (Exit-Code 0)
    let normal = taxo_bin()
        .args(["check", tmp.path.to_str().unwrap()])
        .output()
        .expect("taxo check sollte ausführbar sein");
    assert!(normal.status.success());
    let stderr = String::from_utf8_lossy(&normal.stderr);
    assert!(stderr.contains("WARNUNG"));

    // Strenger Modus (--strict): Warnungen führen zu Exit-Code != 0
    let strict = taxo_bin()
        .args(["check", tmp.path.to_str().unwrap(), "--strict"])
        .output()
        .expect("taxo check --strict sollte ausführbar sein");
    assert!(!strict.status.success());
}

#[test]
fn cli_parse_applies_unknown_fallback_and_warns_on_missing_media_metadata() {
    let tmp = TempDir::new("unknown_fallback");
    let doc_path = tmp.create_file(
        "Quercus_robur.taxo",
        "---\nrank: species\n---\n\n== Beschreibung ==\nTest.\n",
    );
    tmp.create_file("Quercus_robur.habitus.jpg", "");

    let output = taxo_bin()
        .args(["parse", doc_path.to_str().unwrap()])
        .output()
        .expect("taxo parse sollte ausführbar sein");

    assert!(output.status.success());

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Warnung:"));
    assert!(stderr.contains("unknown"));

    let stdout = String::from_utf8(output.stdout).expect("stdout sollte UTF-8 sein");
    let json: serde_json::Value =
        serde_json::from_str(&stdout).expect("stdout sollte gültiges JSON sein");
    assert_eq!(json["media"][0]["metadata"]["author"], "unknown");
    assert_eq!(json["media"][0]["metadata"]["license"], "unknown");
}

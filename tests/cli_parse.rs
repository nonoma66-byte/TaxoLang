//! Integrationstests für das kompilierte `taxo`-Binary (`taxo parse <datei|ordner>`).

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn taxo_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_taxo"))
}

fn create_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Systemzeit sollte nach 1970 liegen")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("taxo_parse_{label}_{nanos}"));
    fs::create_dir_all(&dir).expect("Temporärer Ordner sollte angelegt werden können");
    dir
}

#[test]
fn cli_parse_outputs_valid_json_for_all_examples() {
    let examples = [
        ("examples/Quercus_robur.taxo", "Quercus", "Stieleiche"),
        (
            "examples/Haemanthus_albiflos.taxo",
            "Haemanthus",
            "Weißblütige Blutblume",
        ),
        ("examples/Garam_Masala.taxo", "blend", "Garam Masala"),
        (
            "examples/Olivenoel_nativ_extra.taxo",
            "oil",
            "Olivenöl nativ extra",
        ),
        ("examples/TaxoLang_Kern.taxo", "slide", "TaxoLang im Kern"),
    ];

    for (path, expected_meta, expected_text) in examples {
        let output = taxo_bin()
            .args(["parse", path])
            .output()
            .expect("taxo-Binary sollte ausführbar sein");

        assert!(
            output.status.success(),
            "Erwartete Exit-Code 0 für {path}, stderr war: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.stderr.is_empty(),
            "Erwartete leeres stderr für {path}, bekam: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        let stdout = String::from_utf8(output.stdout).expect("stdout sollte gültiges UTF-8 sein");
        let parsed: serde_json::Value =
            serde_json::from_str(&stdout).expect("stdout sollte gültiges JSON sein");

        assert!(parsed.get("meta").is_some(), "JSON braucht Feld 'meta'");
        assert!(
            parsed.get("sections").is_some(),
            "JSON braucht Feld 'sections'"
        );
        assert!(stdout.contains(expected_meta));
        assert!(stdout.contains(expected_text));
    }
}

#[test]
fn cli_parse_reports_missing_file_on_stderr() {
    let output = taxo_bin()
        .args(["parse", "examples/gibts_nicht.taxo"])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Fehler:"));
    assert!(stderr.contains("gibts_nicht.taxo"));
}

#[test]
fn cli_parse_directory_exports_examples_collection_as_json() {
    let output = taxo_bin()
        .args(["parse", "examples"])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");

    assert!(
        output.status.success(),
        "Erwartete Exit-Code 0, stderr war: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("stdout sollte gültiges UTF-8 sein");
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("stdout sollte gültiges Sammlungs-JSON sein");

    assert_eq!(parsed["profile"], "TaxoLang Biologie");
    let docs = parsed["documents"]
        .as_array()
        .expect("Sammlungs-JSON braucht Array 'documents'");
    assert_eq!(docs.len(), 5);

    let ids: Vec<&str> = docs.iter().filter_map(|doc| doc["id"].as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "Garam_Masala",
            "Haemanthus_albiflos",
            "Olivenoel_nativ_extra",
            "Quercus_robur",
            "TaxoLang_Kern",
        ]
    );
}

#[test]
fn cli_parse_directory_supports_custom_profile_nested_media_and_all_formats() {
    let root = create_temp_dir("kosmos");
    let sub = root.join("projekte");
    fs::create_dir_all(&sub).expect("Unterordner sollte anlegbar sein");

    fs::write(
        root.join(".profile.toml"),
        r#"[profile]
name = "kosmos"
file_extension = ".taxo"

[taxonomy]
kind_field = "kind"
allowed_kinds = ["cluster", "slide"]

[frontmatter]
required = ["kind", "lang"]

[media]
require_metadata = true
required_fields = ["author", "license"]
missing_fallback = "unknown"
default_author = "Sven Hertel"
default_license = "CC-BY-SA 4.0"
"#,
    )
    .expect("Profil-Datei sollte schreibbar sein");

    fs::write(
        root.join("Start.taxo"),
        "---\nkind: cluster\nlang: de\ntitle: Kosmos\n---\n\n== Einstieg ==\nWillkommen im #Kosmos.\n&Vertieft{TaxoLang_Kern}\n",
    )
    .expect("Start.taxo sollte schreibbar sein");

    fs::write(
        sub.join("TaxoLang_Kern.taxo"),
        "---\nkind: slide\nlang: de\nparent: Start\ntitle: TaxoLang im Kern\n---\n\n== Kernaussage ==\nReiner UTF-8-Klartext.\n\n> Regie: Kurz wirken lassen.\n",
    )
    .expect("TaxoLang_Kern.taxo sollte schreibbar sein");

    fs::write(sub.join("TaxoLang_Kern.slide.png"), b"fake-png")
        .expect("Dummy-Bild sollte schreibbar sein");

    // 1. JSON-Sammlungs-Export inkl. relativer `/`-Pfade (ohne Backslashes)
    let json_out = taxo_bin()
        .args(["parse", root.to_str().unwrap()])
        .output()
        .expect("taxo parse <ordner> sollte ausführbar sein");

    assert!(
        json_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&json_out.stderr)
    );
    let json_text = String::from_utf8(json_out.stdout).expect("UTF-8");
    let parsed: serde_json::Value = serde_json::from_str(&json_text).expect("Gültiges JSON");

    assert_eq!(parsed["profile"], "kosmos");
    let docs = parsed["documents"].as_array().expect("documents-Array");
    assert_eq!(docs.len(), 2);

    let kern = docs
        .iter()
        .find(|d| d["id"] == "TaxoLang_Kern")
        .expect("TaxoLang_Kern muss enthalten sein");
    assert_eq!(kern["normalized_id"], "taxolang_kern");
    assert_eq!(kern["path"], "projekte/TaxoLang_Kern.taxo");
    assert_eq!(kern["media"][0]["path"], "projekte/TaxoLang_Kern.slide.png");
    assert_eq!(kern["media"][0]["metadata"]["author"], "Sven Hertel");
    assert_eq!(kern["media"][0]["metadata"]["license"], "CC-BY-SA 4.0");

    // 2. CSV-Sammlungs-Export
    let csv_out = taxo_bin()
        .args(["parse", root.to_str().unwrap(), "--format", "csv"])
        .output()
        .expect("taxo parse <ordner> --format csv sollte ausführbar sein");
    assert!(csv_out.status.success());
    let csv_text = String::from_utf8(csv_out.stdout).expect("UTF-8");
    assert!(csv_text.starts_with("document,section,type,key,value,unit_or_kind\n"));
    assert!(csv_text.contains("Start,Einstieg,relation,Vertieft,TaxoLang_Kern,"));

    // 3. Markdown-Sammlungs-Export
    let md_out = taxo_bin()
        .args(["parse", root.to_str().unwrap(), "--format", "md"])
        .output()
        .expect("taxo parse <ordner> --format md sollte ausführbar sein");
    assert!(md_out.status.success());
    let md_text = String::from_utf8(md_out.stdout).expect("UTF-8");
    assert!(md_text.contains("\n\n---\n\n"));
    assert!(md_text.contains("> Regie: Kurz wirken lassen."));

    let _ = fs::remove_dir_all(&root);
}

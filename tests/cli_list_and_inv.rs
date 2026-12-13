//! Integrationstests für die Nebenformate `.taxo.list` und `.taxo.inv`
//! in `taxo parse` und `taxo check`.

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
        "taxo_cli_list_{label}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("Temporäres Testverzeichnis sollte anlegbar sein");
    dir
}

#[test]
fn cli_parse_supports_taxo_list_and_inv_in_all_formats_without_mixing_collection_scan() {
    let temp = make_temp_dir("parse_companions");
    let taxo_path = temp.join("Quercus_robur.taxo");
    let list_path = temp.join("Exkursion.taxo.list");
    let inv_path = temp.join("Bestand.taxo.inv");

    fs::write(
        &taxo_path,
        "---\nrank: species\nparent: Quercus\n---\n\n== Beschreibung ==\n~Quercus pedunculata{syn}\n",
    )
    .expect("Stammdatei sollte schreibbar sein");

    fs::write(
        &list_path,
        "---\ntitle: \"Exkursion\"\n---\n\n== Funde ==\n- [x] 3x @Stieleiche{Quercus robur} #Zustand{vital}\n  > Nordhang\n",
    )
    .expect("Listendatei sollte schreibbar sein");

    fs::write(
        &inv_path,
        "---\ntitle: \"Bestand\"\n---\n\n== Regal ==\n- [INV-001] 2x @Stieleiche{Quercus robur} #Menge{45%g}\n- [x] [INV-002] @Quercus pedunculata #Status{zurückgegeben}\n",
    )
    .expect("Inventardatei sollte schreibbar sein");

    // 1. Einzeldatei .taxo.list -> JSON
    let list_json_out = taxo_bin()
        .args(["parse", list_path.to_str().unwrap()])
        .output()
        .expect("taxo parse .taxo.list sollte ausführbar sein");
    assert!(
        list_json_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&list_json_out.stderr)
    );
    assert!(list_json_out.stderr.is_empty());

    let list_json: Value =
        serde_json::from_slice(&list_json_out.stdout).expect("JSON sollte gültig sein");
    assert_eq!(list_json["kind"], "list");
    assert_eq!(list_json["sections"][0]["items"][0]["checked"], true);
    assert_eq!(list_json["sections"][0]["items"][0]["quantity"], 3);

    // 2. Einzeldatei .taxo.inv -> JSON, CSV, MD
    let inv_json_out = taxo_bin()
        .args(["parse", inv_path.to_str().unwrap(), "--format", "json"])
        .output()
        .expect("taxo parse .taxo.inv sollte ausführbar sein");
    assert!(inv_json_out.status.success());
    let inv_json: Value =
        serde_json::from_slice(&inv_json_out.stdout).expect("JSON sollte gültig sein");
    assert_eq!(inv_json["kind"], "inventory");
    assert_eq!(inv_json["sections"][0]["items"][0]["id"], "INV-001");
    assert_eq!(inv_json["sections"][0]["items"][1]["checked"], true);

    let inv_csv_out = taxo_bin()
        .args(["parse", inv_path.to_str().unwrap(), "--format", "csv"])
        .output()
        .expect("taxo parse .taxo.inv --format csv sollte ausführbar sein");
    assert!(inv_csv_out.status.success());
    let inv_csv = String::from_utf8(inv_csv_out.stdout).expect("UTF-8");
    assert!(inv_csv.contains("Regal,INV-001,,2,"));

    let inv_md_out = taxo_bin()
        .args(["parse", inv_path.to_str().unwrap(), "--format", "md"])
        .output()
        .expect("taxo parse .taxo.inv --format md sollte ausführbar sein");
    assert!(inv_md_out.status.success());
    let inv_md = String::from_utf8(inv_md_out.stdout).expect("UTF-8");
    assert!(inv_md.contains("# Bestand"));
    assert!(inv_md.contains("- [x] **[INV-002]**"));

    // 3. Ordner-Scan (`taxo parse <ordner>`) erfasst ausschließlich Stammdateien (.taxo).
    let dir_out = taxo_bin()
        .args(["parse", temp.to_str().unwrap()])
        .output()
        .expect("taxo parse <ordner> sollte ausführbar sein");
    assert!(dir_out.status.success());
    let dir_json: Value = serde_json::from_slice(&dir_out.stdout).expect("JSON sollte gültig sein");
    assert_eq!(dir_json["documents"].as_array().map(Vec::len), Some(1));
    assert_eq!(dir_json["documents"][0]["id"], "Quercus_robur");

    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn cli_check_validates_list_and_inv_links_aliases_and_duplicate_ids() {
    let temp = make_temp_dir("check_companions");
    fs::write(
        temp.join("Quercus_robur.taxo"),
        "---\nrank: species\nparent: Quercus\n---\n\n== Beschreibung ==\n~Quercus pedunculata{syn}\n",
    )
    .expect("Stammdatei sollte schreibbar sein");

    fs::write(
        temp.join("Funde.taxo.list"),
        "- @Stieleiche{Quercus robur}\n- @Alteiche{Quercus pedunculata}\n- @Fehlendes_Taxon\n",
    )
    .expect("Listendatei sollte schreibbar sein");

    fs::write(
        temp.join("Lager.taxo.inv"),
        "- [INV-001] 2x @Stieleiche{Quercus robur}\n- [inv-001] 1x @Stieleiche{Quercus robur}\n",
    )
    .expect("Inventardatei sollte schreibbar sein");

    let out = taxo_bin()
        .args(["check", temp.to_str().unwrap()])
        .output()
        .expect("taxo check sollte ausführbar sein");

    // Normalmodus: nur Warnungen/Hinweise, keine Fehler -> Exit-Code 0.
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let stdout = String::from_utf8(out.stdout).expect("UTF-8");
    let stderr = String::from_utf8(out.stderr).expect("UTF-8");
    assert!(stdout.contains("Geprüft: 3 Datei(en)"));
    assert!(stderr.contains("über Alias-Tabelle auf 'Quercus robur' aufgelöst"));
    assert!(stderr.contains("Toter Verweis @'Fehlendes_Taxon'"));
    assert!(stderr.contains("Doppelte Inventar-ID '[inv-001]'"));

    // Im --strict-Modus müssen Warnungen zu Exit-Code != 0 führen.
    let strict_out = taxo_bin()
        .args(["check", temp.to_str().unwrap(), "--strict"])
        .output()
        .expect("taxo check --strict sollte ausführbar sein");
    assert!(!strict_out.status.success());

    let _ = fs::remove_dir_all(&temp);
}

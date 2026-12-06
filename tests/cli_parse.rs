//! Integrationstests für das kompilierte `taxo`-Binary (`taxo parse <datei>`).

use std::process::Command;

fn taxo_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_taxo"))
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

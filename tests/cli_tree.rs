//! Integrationstests für `taxo tree <ordner>`.

use std::process::Command;

fn taxo_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_taxo"))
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
fn cli_tree_reports_missing_directory_on_stderr() {
    let output = taxo_bin()
        .args(["tree", "ordner_existiert_nicht_12345"])
        .output()
        .expect("taxo-Binary sollte ausführbar sein");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Fehler:"));
}

//! Integrationstests für `taxo parse --format csv|tsv|md` und `taxo new`.

use std::process::Command;

fn taxo_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_taxo"))
}

#[test]
fn cli_parse_supports_csv_tsv_and_markdown_formats() {
    let csv = taxo_bin()
        .args(["parse", "examples/Quercus_robur.taxo", "--format", "csv"])
        .output()
        .expect("CSV-Export sollte ausführbar sein");
    assert!(csv.status.success());
    let csv_out = String::from_utf8(csv.stdout).expect("UTF-8");
    assert!(csv_out.starts_with("section,type,key,value,unit_or_kind\n"));
    assert!(csv_out.contains("Wuchshöhe,20-40,m"));

    let tsv = taxo_bin()
        .args(["parse", "examples/Quercus_robur.taxo", "--format", "tsv"])
        .output()
        .expect("TSV-Export sollte ausführbar sein");
    assert!(tsv.status.success());
    let tsv_out = String::from_utf8(tsv.stdout).expect("UTF-8");
    assert!(tsv_out.starts_with("section\ttype\tkey\tvalue\tunit_or_kind\n"));
    assert!(tsv_out.contains("Wuchshöhe\t20-40\tm"));

    let md = taxo_bin()
        .args(["parse", "examples/Quercus_robur.taxo", "--format", "md"])
        .output()
        .expect("Markdown-Export sollte ausführbar sein");
    assert!(md.status.success());
    let md_out = String::from_utf8(md.stdout).expect("UTF-8");
    assert!(md_out.starts_with("# *Quercus robur* L. (1753)"));
    assert!(md_out.contains("*Quercus pedunculata*"));
    assert!(md_out.contains("> Bestimmungshinweis:"));
}

#[test]
fn cli_new_outputs_valid_template_to_stdout_and_filename_hint_to_stderr() {
    let output = taxo_bin()
        .args(["new", "Quercus robur subsp. robur"])
        .output()
        .expect("taxo new sollte ausführbar sein");

    assert!(output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("UTF-8");
    assert!(stderr.contains("Quercus_robur_subsp_robur.taxo"));

    let stdout = String::from_utf8(output.stdout).expect("UTF-8");
    let parsed = taxo::parse_document(&stdout)
        .expect("Ausgabe von `taxo new` muss direkt wieder parsebar sein");
    assert_eq!(parsed.meta["rank"], "subsp");
    assert_eq!(parsed.meta["genus"], "Quercus");
    assert_eq!(parsed.meta["epithet"], "robur");
}

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Kommandozeilen-Oberfläche für TaxoLang.
#[derive(Debug, Parser)]
#[command(name = "taxo", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Liest eine TaxoLang-Datei ein und gibt die strukturierte Darstellung als JSON aus.
    Parse {
        /// Pfad zur Eingabedatei (z. B. examples/Quercus_robur.taxo).
        path: PathBuf,
    },
    /// Baut den Stammbaum eines Sammlungsordners über `parent:`/`parents:` als ASCII-Baum auf.
    Tree {
        /// Pfad zum Sammlungsordner (z. B. examples).
        path: PathBuf,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::Parse { path } => match parse_file_to_json(&path) {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(message) => {
                eprintln!("Fehler: {message}");
                ExitCode::FAILURE
            }
        },
        Commands::Tree { path } => match build_ascii_tree(&path) {
            Ok((ascii, cycle_count)) => {
                if !ascii.is_empty() {
                    println!("{ascii}");
                }
                if cycle_count > 0 {
                    eprintln!(
                        "Warnung: {cycle_count} Zirkelbezug/Zirkelbezüge im Stammbaum erkannt."
                    );
                }
                ExitCode::SUCCESS
            }
            Err(message) => {
                eprintln!("Fehler: {message}");
                ExitCode::FAILURE
            }
        },
    }
}

/// Liest eine Datei ein, parst sie als TaxoLang-Dokument (inkl. Medien im selben
/// Ordner) und serialisiert das Ergebnis als JSON.
fn parse_file_to_json(path: &Path) -> Result<String, String> {
    let content = fs::read_to_string(path).map_err(|err| {
        format!(
            "Datei '{}' konnte nicht gelesen werden: {err}",
            path.display()
        )
    })?;

    let mut document = taxo::parse_document(&content).map_err(|err| {
        format!(
            "Datei '{}' konnte nicht geparst werden: {err}",
            path.display()
        )
    })?;

    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
        let defaults = taxo::media::MediaMetadata::default();
        document.media =
            taxo::media::find_media_for_document(path, stem, &document.meta, &defaults).map_err(
                |err| {
                    format!(
                        "Medien für '{}' konnten nicht ermittelt werden: {err}",
                        path.display()
                    )
                },
            )?;
    }

    serde_json::to_string_pretty(&document)
        .map_err(|err| format!("JSON-Serialisierung fehlgeschlagen: {err}"))
}

/// Erzeugt den ASCII-Stammbaum für einen Ordner und meldet die Anzahl erkannter Zyklen.
fn build_ascii_tree(path: &Path) -> Result<(String, usize), String> {
    let tree =
        taxo::tree::TaxoTree::from_directory(path, ".taxo").map_err(|err| err.to_string())?;
    let cycle_count = tree.find_cycles().len();
    Ok((tree.render_ascii(), cycle_count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_parse_subcommand() {
        let cli = Cli::try_parse_from(["taxo", "parse", "examples/Quercus_robur.taxo"])
            .expect("CLI-Aufruf sollte gültig sein");

        match cli.command {
            Commands::Parse { path } => {
                assert_eq!(path, PathBuf::from("examples/Quercus_robur.taxo"));
            }
            Commands::Tree { .. } => panic!("Erwartete Parse-Subcommand"),
        }
    }

    #[test]
    fn parses_tree_subcommand() {
        let cli = Cli::try_parse_from(["taxo", "tree", "examples"])
            .expect("CLI-Aufruf sollte gültig sein");

        match cli.command {
            Commands::Tree { path } => {
                assert_eq!(path, PathBuf::from("examples"));
            }
            Commands::Parse { .. } => panic!("Erwartete Tree-Subcommand"),
        }
    }
}

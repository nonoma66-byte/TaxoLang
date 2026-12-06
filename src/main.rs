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
    }
}

/// Liest eine Datei ein, parst sie als TaxoLang-Dokument und serialisiert das Ergebnis als JSON.
fn parse_file_to_json(path: &Path) -> Result<String, String> {
    let content = fs::read_to_string(path).map_err(|err| {
        format!(
            "Datei '{}' konnte nicht gelesen werden: {err}",
            path.display()
        )
    })?;

    let document = taxo::parse_document(&content).map_err(|err| {
        format!(
            "Datei '{}' konnte nicht geparst werden: {err}",
            path.display()
        )
    })?;

    serde_json::to_string_pretty(&document)
        .map_err(|err| format!("JSON-Serialisierung fehlgeschlagen: {err}"))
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
        }
    }
}

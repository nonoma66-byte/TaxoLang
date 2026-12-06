use std::path::PathBuf;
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
    /// Liest eine TaxoLang-Datei ein und gibt die strukturierte Darstellung aus.
    Parse {
        /// Pfad zur Eingabedatei (z. B. examples/Quercus_robur.taxo).
        path: PathBuf,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::Parse { path } => {
            // In T1.2–T1.4 folgt hier das eigentliche Einlesen und Parsen.
            eprintln!(
                "taxo parse ist bereit (Ziel: '{}') – Parser folgt in T1.2–T1.4.",
                path.display()
            );
            ExitCode::SUCCESS
        }
    }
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

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use taxo::export::{generate_new_template, sanitize_filename, to_csv, to_markdown, to_tsv};
use taxo::media::{MediaMetadata, find_media_for_document};
use taxo::profile::{ResolvedProfile, resolve_profile};

/// Kommandozeilen-Oberfläche für TaxoLang.
#[derive(Debug, Parser)]
#[command(name = "taxo", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

/// Unterstützte Ausgabeformate für `taxo parse`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum OutputFormat {
    Json,
    Csv,
    Tsv,
    Md,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Liest eine TaxoLang-Datei ein und gibt sie im gewählten Format auf stdout aus.
    Parse {
        /// Pfad zur Eingabedatei (z. B. examples/Quercus_robur.taxo).
        path: PathBuf,
        /// Ausgabeformat: json, csv, tsv oder md.
        #[arg(short, long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
        /// Optionales explizites Fachprofil (`.profile.toml`).
        #[arg(long)]
        profile: Option<PathBuf>,
    },
    /// Baut den Stammbaum eines Sammlungsordners über `parent:`/`parents:` als ASCII-Baum auf.
    Tree {
        /// Pfad zum Sammlungsordner (z. B. examples).
        path: PathBuf,
    },
    /// Validiert einen Sammlungsordner (Pflichtfelder, Links, Synonyme, Zyklen, Medien).
    Check {
        /// Pfad zum Sammlungsordner (z. B. examples).
        path: PathBuf,
        /// Strenger Modus: Auch Warnungen führen zu Exit-Code != 0.
        #[arg(long)]
        strict: bool,
        /// Optionales explizites Fachprofil (`.profile.toml`).
        #[arg(long)]
        profile: Option<PathBuf>,
    },
    /// Erzeugt ein sauberes `.taxo`-Grundgerüst auf stdout (schreibfrei).
    New {
        /// Name des neuen Eintrags (z. B. "Quercus robur").
        name: String,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::Parse {
            path,
            format,
            profile,
        } => match parse_file(&path, format, profile.as_deref()) {
            Ok((output, warnings)) => {
                for warning in warnings {
                    eprintln!("Warnung: {warning}");
                }
                println!("{output}");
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
        Commands::Check {
            path,
            strict,
            profile,
        } => run_check(&path, strict, profile.as_deref()),
        Commands::New { name } => {
            let suggested_file = sanitize_filename(&name, ".taxo");
            eprintln!("Hinweis: Vorgeschlagener Dateiname: {suggested_file}");
            print!("{}", generate_new_template(&name));
            ExitCode::SUCCESS
        }
    }
}

/// Liest eine Datei ein, parst sie als TaxoLang-Dokument (inkl. Medien im selben
/// Ordner und optionalem `"unknown"`-Fallback aus dem Profil) und formatiert die Ausgabe.
fn parse_file(
    path: &Path,
    format: OutputFormat,
    explicit_profile: Option<&Path>,
) -> Result<(String, Vec<String>), String> {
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

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_else(|| ".taxo".to_string());

    let resolved = resolve_profile(explicit_profile, path, &ext).map_err(|err| err.to_string())?;
    let mut warnings = Vec::new();
    if let ResolvedProfile::SyntaxOnly { warning } = &resolved {
        warnings.push(warning.clone());
    }

    let stem = path.file_stem().and_then(|s| s.to_str());
    if let Some(stem_str) = stem {
        let fallback_defaults = MediaMetadata::default();
        let profile_ref = resolved.profile();
        let media_defaults = profile_ref.map_or(&fallback_defaults, |p| &p.media.defaults);

        let mut media_items =
            find_media_for_document(path, stem_str, &document.meta, media_defaults).map_err(
                |err| {
                    format!(
                        "Medien für '{}' konnten nicht ermittelt werden: {err}",
                        path.display()
                    )
                },
            )?;

        if let Some(prof) = profile_ref
            && prof.media.require_metadata
        {
            for item in &mut media_items {
                let missing = item
                    .metadata
                    .missing_required_fields(&prof.media.required_fields);
                if !missing.is_empty() {
                    warnings.push(format!(
                        "Fehlende Medien-Pflichtfelder ({}) bei '{}' – ersetze im Export durch '{}'",
                        missing.join(", "),
                        item.file_name,
                        prof.media.missing_fallback
                    ));
                    item.metadata = item.metadata.with_missing_fallback(
                        &prof.media.required_fields,
                        &prof.media.missing_fallback,
                    );
                }
            }
        }

        document.media = media_items;
    }

    let rendered = match format {
        OutputFormat::Json => serde_json::to_string_pretty(&document)
            .map_err(|err| format!("JSON-Serialisierung fehlgeschlagen: {err}"))?,
        OutputFormat::Csv => to_csv(&document),
        OutputFormat::Tsv => to_tsv(&document),
        OutputFormat::Md => to_markdown(&document, stem),
    };

    Ok((rendered, warnings))
}

/// Erzeugt den ASCII-Stammbaum für einen Ordner und meldet die Anzahl erkannter Zyklen.
fn build_ascii_tree(path: &Path) -> Result<(String, usize), String> {
    let tree =
        taxo::tree::TaxoTree::from_directory(path, ".taxo").map_err(|err| err.to_string())?;
    let cycle_count = tree.find_cycles().len();
    Ok((tree.render_ascii(), cycle_count))
}

/// Führt `taxo check` aus: Diagnosen gehen auf `stderr`, Zusammenfassung auf `stdout`.
fn run_check(path: &Path, strict: bool, explicit_profile: Option<&Path>) -> ExitCode {
    let resolved = match resolve_profile(explicit_profile, path, ".taxo") {
        Ok(res) => res,
        Err(err) => {
            eprintln!("Fehler: {err}");
            return ExitCode::FAILURE;
        }
    };

    if let ResolvedProfile::SyntaxOnly { warning } = &resolved {
        eprintln!("Hinweis: {warning}");
    }

    let report = match taxo::check::check_directory(path, resolved.profile()) {
        Ok(report) => report,
        Err(err) => {
            eprintln!("Fehler: {err}");
            return ExitCode::FAILURE;
        }
    };

    for diag in &report.diagnostics {
        eprintln!("{diag}");
    }

    let profile_label = report.profile_name.as_deref().unwrap_or("Syntax-Modus");
    println!(
        "Geprüft: {} Datei(en) (Profil: {profile_label}) – {} Fehler, {} Warnung(en), {} Hinweis(e).",
        report.checked_files,
        report.error_count(),
        report.warning_count(),
        report.info_count()
    );

    if report.has_failures(strict) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_parse_subcommand_with_format() {
        let cli = Cli::try_parse_from([
            "taxo",
            "parse",
            "examples/Quercus_robur.taxo",
            "--format",
            "md",
        ])
        .expect("CLI-Aufruf sollte gültig sein");

        match cli.command {
            Commands::Parse {
                path,
                format,
                profile,
            } => {
                assert_eq!(path, PathBuf::from("examples/Quercus_robur.taxo"));
                assert_eq!(format, OutputFormat::Md);
                assert_eq!(profile, None);
            }
            _ => panic!("Erwartete Parse-Subcommand"),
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
            _ => panic!("Erwartete Tree-Subcommand"),
        }
    }

    #[test]
    fn parses_check_subcommand_with_strict_and_profile() {
        let cli = Cli::try_parse_from([
            "taxo",
            "check",
            "examples",
            "--strict",
            "--profile",
            "profiles/biologie.profile.toml",
        ])
        .expect("CLI-Aufruf sollte gültig sein");

        match cli.command {
            Commands::Check {
                path,
                strict,
                profile,
            } => {
                assert_eq!(path, PathBuf::from("examples"));
                assert!(strict);
                assert_eq!(
                    profile,
                    Some(PathBuf::from("profiles/biologie.profile.toml"))
                );
            }
            _ => panic!("Erwartete Check-Subcommand"),
        }
    }

    #[test]
    fn parses_new_subcommand() {
        let cli = Cli::try_parse_from(["taxo", "new", "Quercus robur"])
            .expect("CLI-Aufruf sollte gültig sein");

        match cli.command {
            Commands::New { name } => assert_eq!(name, "Quercus robur"),
            _ => panic!("Erwartete New-Subcommand"),
        }
    }
}

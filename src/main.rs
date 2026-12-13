use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use taxo::GenericDocument;
use taxo::export::{
    CollectionDocument, CollectionExport, collection_to_csv, collection_to_markdown,
    collection_to_tsv, generate_new_template, normalize_relative_path, sanitize_filename, to_csv,
    to_markdown, to_tsv,
};
use taxo::list::{ListKind, list_to_csv, list_to_markdown, list_to_tsv, parse_list_document};
use taxo::media::{MediaMetadata, execute_add_image, find_media_for_document, plan_add_image};
use taxo::profile::{
    Profile, ResolvedProfile, builtin_profiles, find_builtin_profile, resolve_profile,
};
use taxo::scanner::scan_directory;

/// Kommandozeilen-Oberfläche für TaxoLang.
#[derive(Debug, Parser)]
#[command(
    name = "taxo",
    version,
    about,
    after_help = "developed by Gemini and an Human"
)]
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

/// Unterstützte Ausgabeformate für `taxo tree`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum TreeFormat {
    Ascii,
    Json,
    Mermaid,
}

/// Unterstützte Ausgabeformate für `taxo add-image`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum AddImageFormat {
    Text,
    Json,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Liest eine Datei oder einen Sammlungsordner ein und gibt das Ergebnis auf stdout aus.
    Parse {
        /// Pfad zur Eingabedatei oder zum Sammlungsordner (z. B. examples/Quercus_robur.taxo oder examples).
        path: PathBuf,
        /// Ausgabeformat: json, csv, tsv oder md.
        #[arg(short, long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
        /// Optionales explizites Fachprofil (`.profile.toml`).
        #[arg(long)]
        profile: Option<PathBuf>,
    },
    /// Baut den Stammbaum eines Sammlungsordners über `parent:`/`parents:` auf.
    Tree {
        /// Pfad zum Sammlungsordner (z. B. examples).
        path: PathBuf,
        /// Ausgabeformat: ascii, json oder mermaid.
        #[arg(short, long, value_enum, default_value_t = TreeFormat::Ascii)]
        format: TreeFormat,
        /// Optionales explizites Fachprofil (`.profile.toml`).
        #[arg(long)]
        profile: Option<PathBuf>,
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
    /// Gibt ein eingebettetes Standardprofil auf stdout aus oder schreibt es gezielt als `.profile.toml`.
    Init {
        /// Name des Standardprofils (z. B. biologie, warenkunde, screen, kosmos).
        profile: Option<String>,
        /// Listet alle eingebetteten Standardprofile mit Kurzbeschreibung auf.
        #[arg(long)]
        list: bool,
        /// Optionaler Zielpfad (Datei oder bestehender Ordner für `.profile.toml`).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Erlaubt das Überschreiben einer bestehenden Zieldatei bei `--output`.
        #[arg(long)]
        force: bool,
    },
    /// Plant oder kopiert/verschiebt ein Bild passend zu einem Dokument und erzeugt das YAML-Schnipsel.
    AddImage {
        /// Pfad zum bestehenden TaxoLang-Dokument (z. B. examples/Quercus_robur.taxo).
        document: PathBuf,
        /// Pfad zur Quell-Bilddatei (z. B. IMG_1234.JPG).
        image: PathBuf,
        /// Semantisches Bild-Suffix (z. B. habitus, blossom, preview).
        #[arg(short, long)]
        suffix: String,
        /// Optionaler Urheber für das YAML-Schnipsel.
        #[arg(long)]
        author: Option<String>,
        /// Optionale Lizenz (z. B. "CC-BY-SA 4.0").
        #[arg(long)]
        license: Option<String>,
        /// Optionales Aufnahmedatum (z. B. "2026-05-12").
        #[arg(long)]
        date: Option<String>,
        /// Optionale Quelle (z. B. URL oder "Eigene Aufnahme").
        #[arg(long)]
        source: Option<String>,
        /// Optionale Bildunterschrift.
        #[arg(long)]
        caption: Option<String>,
        /// Kopiert die Bilddatei tatsächlich an den berechneten Zielpfad.
        #[arg(long, conflicts_with = "move_file")]
        copy: bool,
        /// Verschiebt die Bilddatei tatsächlich an den berechneten Zielpfad.
        #[arg(long = "move", conflicts_with = "copy")]
        move_file: bool,
        /// Ausgabeformat: text (YAML-Schnipsel) oder json (vollständiger AddImagePlan).
        #[arg(short, long, value_enum, default_value_t = AddImageFormat::Text)]
        format: AddImageFormat,
        /// Optionales explizites Fachprofil (`.profile.toml`) zur Suffix-Prüfung.
        #[arg(long)]
        profile: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::Parse {
            path,
            format,
            profile,
        } => match parse_path(&path, format, profile.as_deref()) {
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
        Commands::Tree {
            path,
            format,
            profile,
        } => match build_tree(&path, format, profile.as_deref()) {
            Ok((output, warnings)) => {
                for warning in warnings {
                    eprintln!("Warnung: {warning}");
                }
                if !output.is_empty() {
                    println!("{output}");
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
        Commands::Init {
            profile,
            list,
            output,
            force,
        } => run_init(profile.as_deref(), list, output.as_deref(), force),
        Commands::AddImage {
            document,
            image,
            suffix,
            author,
            license,
            date,
            source,
            caption,
            copy,
            move_file,
            format,
            profile,
        } => {
            let metadata = MediaMetadata {
                author,
                license,
                date,
                source,
                caption,
            };
            run_add_image(
                &document,
                &image,
                &suffix,
                &metadata,
                copy,
                move_file,
                format,
                profile.as_deref(),
            )
        }
    }
}

/// Unterscheidet automatisch zwischen Einzeldatei und Sammlungsordner für `taxo parse`.
fn parse_path(
    path: &Path,
    format: OutputFormat,
    explicit_profile: Option<&Path>,
) -> Result<(String, Vec<String>), String> {
    if path.is_dir() {
        parse_directory(path, format, explicit_profile)
    } else {
        parse_file(path, format, explicit_profile)
    }
}

/// Liest eine Datei ein, parst sie als TaxoLang-Dokument (oder Nebenformat `.taxo.list` /
/// `.taxo.inv`) und formatiert die Ausgabe.
fn parse_file(
    path: &Path,
    format: OutputFormat,
    explicit_profile: Option<&Path>,
) -> Result<(String, Vec<String>), String> {
    let custom_base_ext = match explicit_profile {
        Some(prof_path) => {
            let prof = Profile::from_file(prof_path).map_err(|err| err.to_string())?;
            Some(prof.file_extension)
        }
        None => None,
    };

    let detected_list_kind = custom_base_ext
        .as_deref()
        .and_then(|base| ListKind::from_path_with_base_extension(path, base))
        .or_else(|| ListKind::from_path(path));

    if let Some(kind) = detected_list_kind {
        return parse_list_file(path, kind, format);
    }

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

    let (document, doc_warnings) = load_document_with_media(path, resolved.profile(), None)?;
    warnings.extend(doc_warnings);

    let stem = path.file_stem().and_then(|s| s.to_str());
    let rendered = match format {
        OutputFormat::Json => serde_json::to_string_pretty(&document)
            .map_err(|err| format!("JSON-Serialisierung fehlgeschlagen: {err}"))?,
        OutputFormat::Csv => to_csv(&document),
        OutputFormat::Tsv => to_tsv(&document),
        OutputFormat::Md => to_markdown(&document, stem),
    };

    Ok((rendered, warnings))
}

/// Parst eine `.taxo.list`- oder `.taxo.inv`-Einzeldatei im gewünschten Ausgabeformat.
fn parse_list_file(
    path: &Path,
    kind: ListKind,
    format: OutputFormat,
) -> Result<(String, Vec<String>), String> {
    let content = fs::read_to_string(path).map_err(|err| {
        format!(
            "Datei '{}' konnte nicht gelesen werden: {err}",
            path.display()
        )
    })?;

    let document = parse_list_document(&content, kind).map_err(|err| {
        format!(
            "Datei '{}' konnte nicht geparst werden: {err}",
            path.display()
        )
    })?;

    let rendered = match format {
        OutputFormat::Json => serde_json::to_string_pretty(&document)
            .map_err(|err| format!("JSON-Serialisierung fehlgeschlagen: {err}"))?,
        OutputFormat::Csv => list_to_csv(&document),
        OutputFormat::Tsv => list_to_tsv(&document),
        OutputFormat::Md => list_to_markdown(&document),
    };

    Ok((rendered, Vec::new()))
}

/// Scannt einen Ordner rekursiv, parst alle passenden Dateien und gibt sie
/// gesammelt im gewählten Format aus (JSON inkl. `id`, `normalized_id` und relativen `/`-Pfaden).
fn parse_directory(
    root: &Path,
    format: OutputFormat,
    explicit_profile: Option<&Path>,
) -> Result<(String, Vec<String>), String> {
    let resolved =
        resolve_profile(explicit_profile, root, ".taxo").map_err(|err| err.to_string())?;
    let mut warnings = Vec::new();
    if let ResolvedProfile::SyntaxOnly { warning } = &resolved {
        warnings.push(warning.clone());
    }

    let profile_ref = resolved.profile();
    let extension = profile_ref.map_or(".taxo", |p| p.file_extension.as_str());
    let scan = scan_directory(root, extension).map_err(|err| err.to_string())?;

    for dup in &scan.duplicates {
        let joined = dup
            .paths
            .iter()
            .map(|p| normalize_relative_path(root, p))
            .collect::<Vec<_>>()
            .join(", ");
        warnings.push(format!(
            "Doppelter normalisierter Dateiname '{}' in: {joined}",
            dup.normalized_name
        ));
    }

    let mut documents = Vec::with_capacity(scan.files.len());
    for file in scan.files {
        let (document, doc_warnings) =
            load_document_with_media(&file.path, profile_ref, Some(root))?;
        warnings.extend(doc_warnings);

        documents.push(CollectionDocument {
            id: file.stem,
            normalized_id: file.normalized_name,
            path: normalize_relative_path(root, &file.path),
            document,
        });
    }

    let collection = CollectionExport {
        profile: profile_ref.map(|p| p.name.clone()),
        documents,
    };

    let rendered = match format {
        OutputFormat::Json => serde_json::to_string_pretty(&collection)
            .map_err(|err| format!("JSON-Serialisierung fehlgeschlagen: {err}"))?,
        OutputFormat::Csv => collection_to_csv(&collection),
        OutputFormat::Tsv => collection_to_tsv(&collection),
        OutputFormat::Md => collection_to_markdown(&collection),
    };

    Ok((rendered, warnings))
}

/// Gemeinsamer Lader für Einzel- und Ordner-Export: liest eine Datei ein,
/// ordnet Medien aus demselben Ordner zu und wendet Profil-Fallbacks an.
fn load_document_with_media(
    path: &Path,
    profile_ref: Option<&Profile>,
    relative_media_root: Option<&Path>,
) -> Result<(GenericDocument, Vec<String>), String> {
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

    let mut warnings = Vec::new();
    let stem = path.file_stem().and_then(|s| s.to_str());
    if let Some(stem_str) = stem {
        let fallback_defaults = MediaMetadata::default();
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

        if let Some(root) = relative_media_root {
            for item in &mut media_items {
                item.path = PathBuf::from(normalize_relative_path(root, &item.path));
            }
        }

        document.media = media_items;
    }

    Ok((document, warnings))
}

/// Erzeugt den Stammbaum/Graph für einen Ordner im gewünschten Ausgabeformat
/// und liefert zugehörige Warnungen (z. B. Syntax-Modus oder erkannte Zyklen) separat zurück.
fn build_tree(
    path: &Path,
    format: TreeFormat,
    explicit_profile: Option<&Path>,
) -> Result<(String, Vec<String>), String> {
    let resolved =
        resolve_profile(explicit_profile, path, ".taxo").map_err(|err| err.to_string())?;
    let mut warnings = Vec::new();
    if let ResolvedProfile::SyntaxOnly { warning } = &resolved {
        warnings.push(warning.clone());
    }

    let extension = resolved
        .profile()
        .map_or(".taxo", |p| p.file_extension.as_str());
    let tree =
        taxo::tree::TaxoTree::from_directory(path, extension).map_err(|err| err.to_string())?;

    let cycle_count = tree.find_cycles().len();
    if cycle_count > 0 {
        warnings.push(format!(
            "{cycle_count} Zirkelbezug/Zirkelbezüge im Stammbaum erkannt."
        ));
    }

    let rendered = match format {
        TreeFormat::Ascii => tree.render_ascii(),
        TreeFormat::Json => tree
            .render_json()
            .map_err(|err| format!("JSON-Serialisierung fehlgeschlagen: {err}"))?,
        TreeFormat::Mermaid => tree.render_mermaid(),
    };

    Ok((rendered, warnings))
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

/// Führt `taxo init` aus: listet eingebettete Standardprofile auf, gibt eines auf
/// `stdout` aus oder schreibt es gezielt in eine Datei bzw. einen Ordner.
fn run_init(
    profile_name: Option<&str>,
    list: bool,
    output: Option<&Path>,
    force: bool,
) -> ExitCode {
    if list {
        for entry in builtin_profiles() {
            println!("{:<12} {}", entry.key, entry.description);
        }
        return ExitCode::SUCCESS;
    }

    let Some(name) = profile_name else {
        eprintln!(
            "Fehler: Bitte gib ein Profil an (z. B. `taxo init biologie`) oder nutze `taxo init --list`."
        );
        return ExitCode::FAILURE;
    };

    let Some(entry) = find_builtin_profile(name) else {
        let available = builtin_profiles()
            .iter()
            .map(|p| p.key)
            .collect::<Vec<_>>()
            .join(", ");
        eprintln!("Fehler: Unbekanntes Standardprofil '{name}'. Verfügbar: {available}");
        return ExitCode::FAILURE;
    };

    let Some(target) = output else {
        print!("{}", entry.toml);
        return ExitCode::SUCCESS;
    };

    let dest = if target.is_dir() {
        target.join(".profile.toml")
    } else {
        target.to_path_buf()
    };

    if dest.exists() && !force {
        eprintln!(
            "Fehler: Zieldatei '{}' existiert bereits. Nutze `--force` zum Überschreiben.",
            dest.display()
        );
        return ExitCode::FAILURE;
    }

    match fs::write(&dest, entry.toml) {
        Ok(()) => {
            println!(
                "Profil '{}' nach '{}' geschrieben.",
                entry.key,
                dest.display()
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!(
                "Fehler: Profil '{}' konnte nicht nach '{}' geschrieben werden: {err}",
                entry.key,
                dest.display()
            );
            ExitCode::FAILURE
        }
    }
}

/// Führt `taxo add-image` aus: plant Zielpfad + nächste freie Suffix-Nummer + YAML-Schnipsel
/// und kopiert/verschiebt die Bilddatei auf expliziten Wunsch (`--copy` / `--move`).
#[allow(clippy::too_many_arguments)]
fn run_add_image(
    document: &Path,
    image: &Path,
    suffix: &str,
    metadata: &MediaMetadata,
    copy: bool,
    move_file: bool,
    format: AddImageFormat,
    explicit_profile: Option<&Path>,
) -> ExitCode {
    let ext = document
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_else(|| ".taxo".to_string());

    let resolved_profile = match resolve_profile(explicit_profile, document, &ext) {
        Ok(res) => res,
        Err(err) => {
            eprintln!("Fehler: {err}");
            return ExitCode::FAILURE;
        }
    };

    if let ResolvedProfile::SyntaxOnly { warning } = &resolved_profile {
        eprintln!("Hinweis: {warning}");
    }

    let plan = match plan_add_image(document, image, suffix, metadata) {
        Ok(plan) => plan,
        Err(err) => {
            eprintln!("Fehler: {err}");
            return ExitCode::FAILURE;
        }
    };

    if let Some(profile) = resolved_profile.profile()
        && !profile.media.allowed_suffixes.is_empty()
        && !profile
            .media
            .allowed_suffixes
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(&plan.suffix))
    {
        eprintln!(
            "Warnung: Suffix '{}' ist im Profil '{}' nicht in allowed_suffixes ({}) gelistet.",
            plan.suffix,
            profile.name,
            profile.media.allowed_suffixes.join(", ")
        );
    }

    if copy || move_file {
        if let Err(err) = execute_add_image(&plan, move_file) {
            eprintln!("Fehler: {err}");
            return ExitCode::FAILURE;
        }
        let action = if move_file { "verschoben" } else { "kopiert" };
        eprintln!(
            "Hinweis: Bild nach '{}' {action}.",
            plan.target_path.display()
        );
    } else {
        eprintln!(
            "Hinweis (Plan-Modus, unverändert): Zieldatei wäre '{}'. Nutze --copy oder --move zum Ausführen.",
            plan.target_path.display()
        );
    }

    match format {
        AddImageFormat::Text => {
            print!("{}", plan.yaml_snippet);
            ExitCode::SUCCESS
        }
        AddImageFormat::Json => match serde_json::to_string_pretty(&plan) {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("Fehler: JSON-Serialisierung fehlgeschlagen: {err}");
                ExitCode::FAILURE
            }
        },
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
            Commands::Tree {
                path,
                format,
                profile,
            } => {
                assert_eq!(path, PathBuf::from("examples"));
                assert_eq!(format, TreeFormat::Ascii);
                assert_eq!(profile, None);
            }
            _ => panic!("Erwartete Tree-Subcommand"),
        }
    }

    #[test]
    fn parses_tree_subcommand_with_format_and_profile() {
        let cli = Cli::try_parse_from([
            "taxo",
            "tree",
            "examples",
            "--format",
            "json",
            "--profile",
            "profiles/warenkunde.profile.toml",
        ])
        .expect("CLI-Aufruf sollte gültig sein");

        match cli.command {
            Commands::Tree {
                path,
                format,
                profile,
            } => {
                assert_eq!(path, PathBuf::from("examples"));
                assert_eq!(format, TreeFormat::Json);
                assert_eq!(
                    profile,
                    Some(PathBuf::from("profiles/warenkunde.profile.toml"))
                );
            }
            _ => panic!("Erwartete Tree-Subcommand"),
        }
    }

    #[test]
    fn parses_tree_subcommand_with_short_mermaid_format() {
        let cli = Cli::try_parse_from(["taxo", "tree", "examples", "-f", "mermaid"])
            .expect("CLI-Aufruf sollte gültig sein");

        match cli.command {
            Commands::Tree {
                path,
                format,
                profile,
            } => {
                assert_eq!(path, PathBuf::from("examples"));
                assert_eq!(format, TreeFormat::Mermaid);
                assert_eq!(profile, None);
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

    #[test]
    fn parses_init_subcommand_variants() {
        let cli_list = Cli::try_parse_from(["taxo", "init", "--list"])
            .expect("init --list sollte gültig sein");
        match cli_list.command {
            Commands::Init {
                profile,
                list,
                output,
                force,
            } => {
                assert_eq!(profile, None);
                assert!(list);
                assert_eq!(output, None);
                assert!(!force);
            }
            _ => panic!("Erwartete Init-Subcommand"),
        }

        let cli_write = Cli::try_parse_from([
            "taxo",
            "init",
            "warenkunde",
            "-o",
            ".profile.toml",
            "--force",
        ])
        .expect("init mit -o und --force sollte gültig sein");
        match cli_write.command {
            Commands::Init {
                profile,
                list,
                output,
                force,
            } => {
                assert_eq!(profile.as_deref(), Some("warenkunde"));
                assert!(!list);
                assert_eq!(output, Some(PathBuf::from(".profile.toml")));
                assert!(force);
            }
            _ => panic!("Erwartete Init-Subcommand"),
        }
    }

    #[test]
    fn parses_add_image_subcommand() {
        let cli = Cli::try_parse_from([
            "taxo",
            "add-image",
            "examples/Quercus_robur.taxo",
            "foto.jpg",
            "--suffix",
            "blossom",
            "--author",
            "Max Mustermann",
            "--copy",
            "--format",
            "json",
        ])
        .expect("add-image-Aufruf sollte gültig sein");

        match cli.command {
            Commands::AddImage {
                document,
                image,
                suffix,
                author,
                copy,
                move_file,
                format,
                ..
            } => {
                assert_eq!(document, PathBuf::from("examples/Quercus_robur.taxo"));
                assert_eq!(image, PathBuf::from("foto.jpg"));
                assert_eq!(suffix, "blossom");
                assert_eq!(author.as_deref(), Some("Max Mustermann"));
                assert!(copy);
                assert!(!move_file);
                assert_eq!(format, AddImageFormat::Json);
            }
            _ => panic!("Erwartete AddImage-Subcommand"),
        }
    }
}

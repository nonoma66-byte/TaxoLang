//! Generischer Sammlungs-Validator für `taxo check <ordner> [--strict]`.
//!
//! Alle fachlichen Regeln (Pflichtfelder, Enum-Werte, erlaubte Relationen,
//! Bild-Suffixe, Medien-Pflichtfelder) kommen ausschließlich aus dem aktiven
//! [`Profile`].

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::GenericDocument;
use crate::ast::InlineNode;
use crate::list::{ListKind, parse_list_document};
use crate::media::{MediaMetadata, find_media_for_document};
use crate::profile::Profile;
use crate::scanner::{ScanError, normalize_stem, scan_directory};
use crate::tree::{TaxoTree, extract_parents};

/// Schweregrad einer Validierungs-Meldung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Error => write!(f, "FEHLER"),
            Self::Warning => write!(f, "WARNUNG"),
            Self::Info => write!(f, "HINWEIS"),
        }
    }
}

/// Einzelne Diagnose-Meldung aus der Validierung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub severity: Severity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.path {
            Some(path) => write!(
                f,
                "[{}] {}: {}",
                self.severity,
                path.display(),
                self.message
            ),
            None => write!(f, "[{}] {}", self.severity, self.message),
        }
    }
}

/// Gesamtbericht eines `taxo check`-Laufs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckReport {
    pub checked_files: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_name: Option<String>,
    pub diagnostics: Vec<Diagnostic>,
}

impl CheckReport {
    pub fn error_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Warning)
            .count()
    }

    pub fn info_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Info)
            .count()
    }

    /// Gibt `true` zurück, wenn der Prüflauf als fehlgeschlagen gilt.
    ///
    /// - Normalmodus (`strict == false`): nur bei echten Fehlern (`Severity::Error`).
    /// - Strenger Modus (`strict == true`): bei Fehlern **oder** Warnungen.
    pub fn has_failures(&self, strict: bool) -> bool {
        if strict {
            self.error_count() > 0 || self.warning_count() > 0
        } else {
            self.error_count() > 0
        }
    }
}

struct ParsedEntry {
    path: PathBuf,
    stem: String,
    normalized_name: String,
    display_name: String,
    doc: GenericDocument,
}

/// Validiert einen kompletten Sammlungsordner gegen ein optionales [`Profile`].
pub fn check_directory(root: &Path, profile: Option<&Profile>) -> Result<CheckReport, ScanError> {
    let extension = profile.map_or(".taxo", |p| p.file_extension.as_str());
    let scan = scan_directory(root, extension)?;

    let mut diagnostics = Vec::new();

    // 1. Projektweite Dateinamen-Eindeutigkeit prüfen
    for dup in &scan.duplicates {
        let joined_paths = dup
            .paths
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            path: None,
            message: format!(
                "Doppelter Dateiname '{}' in mehreren Pfaden: {joined_paths}",
                dup.normalized_name
            ),
        });
    }

    // 2. Alle gefundenen Dateien einlesen und parsen
    let mut checked_files = scan.files.len();
    let mut parsed_entries = Vec::with_capacity(checked_files);

    for file in scan.files {
        let content = match fs::read_to_string(&file.path) {
            Ok(text) => text,
            Err(err) => {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    path: Some(file.path),
                    message: format!("Datei konnte nicht gelesen werden: {err}"),
                });
                continue;
            }
        };

        let doc = match crate::parse_document(&content) {
            Ok(doc) => doc,
            Err(err) => {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    path: Some(file.path),
                    message: format!("Parser-Fehler: {err}"),
                });
                continue;
            }
        };

        let display_name = file.stem.replace('_', " ");
        parsed_entries.push(ParsedEntry {
            path: file.path,
            stem: file.stem,
            normalized_name: file.normalized_name,
            display_name,
            doc,
        });
    }

    // 3. Projektweite Ziel- und Alias-Tabelle aufbauen (Namenswechsel-Schutz)
    let mut known_targets: BTreeMap<String, String> = BTreeMap::new();
    let mut alias_table: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for entry in &parsed_entries {
        known_targets.insert(entry.normalized_name.clone(), entry.display_name.clone());

        for node in entry.doc.all_nodes() {
            if let InlineNode::Alias { label, .. } = node {
                let norm_alias = normalize_stem(label);
                if !norm_alias.is_empty() {
                    alias_table
                        .entry(norm_alias)
                        .or_default()
                        .insert(entry.display_name.clone());
                }
            }
        }
    }

    // 4. Zirkelbezüge im Stammbaum prüfen
    let tree_entries = parsed_entries
        .iter()
        .map(|entry| {
            (
                entry.normalized_name.clone(),
                entry.display_name.clone(),
                extract_parents(&entry.doc.meta),
            )
        })
        .collect();
    let tree = TaxoTree::from_raw_entries(tree_entries);
    for cycle in tree.find_cycles() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            path: None,
            message: format!("Zirkelbezug im Stammbaum erkannt: {}", cycle.join(" -> ")),
        });
    }

    // 5. Einzelprüfungen je Datei (Frontmatter, Links, Relationen, Medien)
    let default_media = MediaMetadata::default();
    let media_defaults = profile.map_or(&default_media, |p| &p.media.defaults);

    for entry in &parsed_entries {
        if let Some(prof) = profile {
            validate_frontmatter(entry, prof, &mut diagnostics);
            validate_relations(entry, prof, &mut diagnostics);
        }

        validate_links(entry, &known_targets, &alias_table, &mut diagnostics);
        validate_media(entry, profile, media_defaults, &mut diagnostics);
    }

    // 6. Nebenformate (.taxo.list und .taxo.inv) auf Syntax, Links und doppelte Inventar-IDs prüfen
    let normalized_base = if extension.starts_with('.') {
        extension.to_string()
    } else {
        format!(".{extension}")
    };
    let companion_specs = [
        (format!("{normalized_base}.list"), ListKind::List),
        (format!("{normalized_base}.inv"), ListKind::Inventory),
    ];

    for (companion_ext, kind) in companion_specs {
        let companion_scan = scan_directory(root, &companion_ext)?;
        checked_files += companion_scan.files.len();

        for file in companion_scan.files {
            let content = match fs::read_to_string(&file.path) {
                Ok(text) => text,
                Err(err) => {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        path: Some(file.path),
                        message: format!("Datei konnte nicht gelesen werden: {err}"),
                    });
                    continue;
                }
            };

            let list_doc = match parse_list_document(&content, kind) {
                Ok(doc) => doc,
                Err(err) => {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        path: Some(file.path),
                        message: format!("Parser-Fehler: {err}"),
                    });
                    continue;
                }
            };

            validate_links_for_nodes(
                &file.path,
                list_doc.all_nodes(),
                &known_targets,
                &alias_table,
                &mut diagnostics,
            );

            if kind == ListKind::Inventory {
                let mut seen_ids: BTreeSet<String> = BTreeSet::new();
                for (_, item) in list_doc.all_items() {
                    if let Some(raw_id) = &item.id {
                        let norm_id = raw_id.to_ascii_lowercase();
                        if !seen_ids.insert(norm_id) {
                            diagnostics.push(Diagnostic {
                                severity: Severity::Warning,
                                path: Some(file.path.clone()),
                                message: format!(
                                    "Doppelte Inventar-ID '[{raw_id}]' innerhalb derselben .inv-Datei"
                                ),
                            });
                        }
                    }
                }
            }
        }
    }

    Ok(CheckReport {
        checked_files,
        profile_name: profile.map(|p| p.name.clone()),
        diagnostics,
    })
}

fn validate_frontmatter(entry: &ParsedEntry, profile: &Profile, diagnostics: &mut Vec<Diagnostic>) {
    for (field_name, spec) in &profile.frontmatter.fields {
        let value = entry.doc.meta.get(field_name);

        if spec.required && value.is_none() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                path: Some(entry.path.clone()),
                message: format!("Pflichtfeld '{field_name}' fehlt im Frontmatter"),
            });
            continue;
        }

        if let Some(val) = value
            && spec.field_type.as_deref() == Some("enum")
            && !spec.values.is_empty()
        {
            match val {
                Value::String(s) if spec.values.iter().any(|allowed| allowed == s) => {}
                Value::String(s) => {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        path: Some(entry.path.clone()),
                        message: format!(
                            "Ungültiger Wert '{s}' für Feld '{field_name}' (erlaubt: {})",
                            spec.values.join(", ")
                        ),
                    });
                }
                _ => {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        path: Some(entry.path.clone()),
                        message: format!("Feld '{field_name}' erwartet einen Textwert"),
                    });
                }
            }
        }
    }
}

fn validate_relations(entry: &ParsedEntry, profile: &Profile, diagnostics: &mut Vec<Diagnostic>) {
    if profile.allowed_relations.is_empty() {
        return;
    }

    for node in entry.doc.all_nodes() {
        if let InlineNode::Relation { relation_type, .. } = node {
            let allowed = profile
                .allowed_relations
                .iter()
                .any(|known| known.eq_ignore_ascii_case(relation_type));
            if !allowed {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    path: Some(entry.path.clone()),
                    message: format!(
                        "Unbekannter Beziehungstyp '&{relation_type}' (nicht im Profil '{}' definiert)",
                        profile.name
                    ),
                });
            }
        }
    }
}

fn validate_links(
    entry: &ParsedEntry,
    known_targets: &BTreeMap<String, String>,
    alias_table: &BTreeMap<String, BTreeSet<String>>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    validate_links_for_nodes(
        &entry.path,
        entry.doc.all_nodes(),
        known_targets,
        alias_table,
        diagnostics,
    );
}

fn validate_links_for_nodes<'a>(
    path: &Path,
    nodes: impl Iterator<Item = &'a InlineNode>,
    known_targets: &BTreeMap<String, String>,
    alias_table: &BTreeMap<String, BTreeSet<String>>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for node in nodes {
        let (sigil, target_raw) = match node {
            InlineNode::EntityRef { label, target } => ("@", target.as_deref().unwrap_or(label)),
            InlineNode::Relation {
                target: Some(target),
                ..
            } => ("&", target.as_str()),
            _ => continue,
        };

        let norm = normalize_stem(target_raw);
        if norm.is_empty() || known_targets.contains_key(&norm) {
            continue;
        }

        if let Some(current_names) = alias_table.get(&norm) {
            let targets = current_names.iter().cloned().collect::<Vec<_>>().join(", ");
            diagnostics.push(Diagnostic {
                severity: Severity::Info,
                path: Some(path.to_path_buf()),
                message: format!(
                    "Verweis {sigil}'{target_raw}' wurde über Alias-Tabelle auf '{targets}' aufgelöst"
                ),
            });
        } else {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                path: Some(path.to_path_buf()),
                message: format!(
                    "Toter Verweis {sigil}'{target_raw}': keine passende Zieldatei oder kein Alias gefunden"
                ),
            });
        }
    }
}

fn validate_media(
    entry: &ParsedEntry,
    profile: Option<&Profile>,
    media_defaults: &MediaMetadata,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let items =
        match find_media_for_document(&entry.path, &entry.stem, &entry.doc.meta, media_defaults) {
            Ok(items) => items,
            Err(err) => {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    path: Some(entry.path.clone()),
                    message: format!("Medien im Ordner konnten nicht geprüft werden: {err}"),
                });
                return;
            }
        };

    let Some(prof) = profile else {
        return;
    };

    for item in items {
        if !prof.media.allowed_suffixes.is_empty()
            && !prof
                .media
                .allowed_suffixes
                .iter()
                .any(|allowed| allowed.eq_ignore_ascii_case(&item.suffix))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                path: Some(entry.path.clone()),
                message: format!(
                    "Unbekanntes Bild-Suffix '{}' bei '{}' (nicht im Profil '{}' definiert)",
                    item.suffix, item.file_name, prof.name
                ),
            });
        }

        if prof.media.require_metadata {
            let missing = item
                .metadata
                .missing_required_fields(&prof.media.required_fields);
            if !missing.is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    path: Some(entry.path.clone()),
                    message: format!(
                        "Fehlende Medien-Pflichtfelder ({}) bei '{}'",
                        missing.join(", "),
                        item.file_name
                    ),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "taxo_check_test_{label}_{}_{}",
                std::process::id(),
                id
            ));
            fs::create_dir_all(&path).expect("Temporärer Testordner sollte anlegbar sein");
            Self { path }
        }

        fn create_file(&self, relative: &str, content: &str) -> PathBuf {
            let full = self.path.join(relative);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent).expect("Unterordner sollte anlegbar sein");
            }
            fs::write(&full, content).expect("Testdatei sollte schreibbar sein");
            full
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn resolves_aliases_and_detects_dead_links_and_media_warnings() {
        let tmp = TempDir::new("aliases_and_media");
        tmp.create_file(
            "Quercus_robur.taxo",
            "---\nrank: species\n---\n\n== Beschreibung ==\nSynonym ~Quercus pedunculata{syn}.\n",
        );
        tmp.create_file("Quercus_robur.habitus.jpg", "");
        tmp.create_file(
            "Fagus_sylvatica.taxo",
            "---\nrank: species\n---\n\n== Beschreibung ==\n\
             Verweis auf @Alte Eiche{Quercus pedunculata}, direkt auf @Stieleiche{Quercus robur}, \
             toter Link @Unbekannt{Pinus sylvestris} und &Verwechslung{Quercus robur}.\n",
        );

        let profile = Profile::builtin_biologie();
        let report = check_directory(&tmp.path, Some(&profile)).expect("Check sollte laufen");

        assert_eq!(report.checked_files, 2);
        assert_eq!(report.error_count(), 0);
        // 1x Info (Alias-Auflösung für Quercus pedunculata)
        assert_eq!(report.info_count(), 1);
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.severity == Severity::Info && d.message.contains("Quercus robur"))
        );
        // 2x Warning (1x toter Link Pinus sylvestris + 1x fehlende Medien-Pflichtfelder)
        assert_eq!(report.warning_count(), 2);
        assert!(!report.has_failures(false));
        assert!(report.has_failures(true));
    }

    #[test]
    fn reports_missing_required_fields_invalid_enums_and_cycles_as_errors() {
        let tmp = TempDir::new("errors");
        tmp.create_file(
            "A.taxo",
            "---\nparent: B\n---\n\n== Text ==\nFehlendes rank-Feld.\n",
        );
        tmp.create_file(
            "B.taxo",
            "---\nrank: fantasie_rang\nparent: A\n---\n\n== Text ==\nUngültiger Enum-Wert.\n",
        );

        let profile = Profile::builtin_biologie();
        let report = check_directory(&tmp.path, Some(&profile)).expect("Check sollte laufen");

        // 1x fehlendes Pflichtfeld `rank`, 1x ungültiger Enum-Wert, 1x Zyklus A <-> B
        assert!(report.error_count() >= 3);
        assert!(report.has_failures(false));
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.message.contains("Pflichtfeld 'rank'"))
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.message.contains("Ungültiger Wert 'fantasie_rang'"))
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.message.contains("Zirkelbezug"))
        );
    }
}

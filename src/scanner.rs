//! Rekursiver Ordner-Scan, Basisnamen-Normalisierung und Eindeutigkeitsprüfung.
//!
//! Hierarchien entstehen in TaxoLang niemals über Ordnerpfade, sondern
//! ausschließlich über `parent:`/`parents:` im Frontmatter. Alle Unterordner
//! einer Sammlung werden daher flach erfasst und ihre Dateinamen projektweit
//! auf Eindeutigkeit geprüft.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// Fehler beim Scannen eines Sammlungsordners.
#[derive(Debug)]
pub enum ScanError {
    /// Der übergebene Pfad existiert nicht oder ist kein Verzeichnis.
    NotADirectory(PathBuf),
    /// Dateisystemfehler beim Lesen eines Ordners.
    Io { path: PathBuf, source: io::Error },
    /// Mindestens zwei Dateien teilen denselben normalisierten Basisnamen.
    DuplicateNames(Vec<DuplicateName>),
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotADirectory(path) => {
                write!(
                    f,
                    "Pfad '{}' existiert nicht oder ist kein Ordner",
                    path.display()
                )
            }
            Self::Io { path, source } => {
                write!(
                    f,
                    "Ordner '{}' konnte nicht gelesen werden: {source}",
                    path.display()
                )
            }
            Self::DuplicateNames(duplicates) => {
                write!(
                    f,
                    "Doppelte Dateinamen gefunden ({} Konflikt(e))",
                    duplicates.len()
                )
            }
        }
    }
}

impl std::error::Error for ScanError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::NotADirectory(_) | Self::DuplicateNames(_) => None,
        }
    }
}

/// Eine beim Ordner-Scan gefundene TaxoLang-Datei.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScannedFile {
    /// Pfad zur Datei.
    pub path: PathBuf,
    /// Original-Basisname ohne Dateiendung (z. B. `"Quercus_robur"`).
    pub stem: String,
    /// Normalisierter Basisname für Abgleich & Eindeutigkeitsprüfung
    /// (Kleinbuchstaben; Leerzeichen und Bindestriche werden zu `_`).
    pub normalized_name: String,
}

/// Beschreibt eine projektweite Kollision mehrerer Dateien mit identischem
/// normalisiertem Basisnamen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DuplicateName {
    /// Gemeinsamer normalisierter Basisname.
    pub normalized_name: String,
    /// Alle kollidierenden Dateipfade in deterministischer Reihenfolge.
    pub paths: Vec<PathBuf>,
}

/// Ergebnis eines rekursiven Ordner-Scans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScanResult {
    /// Alle gefundenen Dateien in deterministischer Pfad-Reihenfolge.
    pub files: Vec<ScannedFile>,
    /// Gefundene Namenskollisionen (leer, wenn alle Dateinamen eindeutig sind).
    pub duplicates: Vec<DuplicateName>,
}

impl ScanResult {
    /// Gibt `true` zurück, wenn mindestens eine Namenskollision existiert.
    pub fn has_duplicates(&self) -> bool {
        !self.duplicates.is_empty()
    }

    /// Liefert `Err(ScanError::DuplicateNames)` zurück, falls Kollisionen vorliegen.
    pub fn ensure_unique(&self) -> Result<(), ScanError> {
        if self.duplicates.is_empty() {
            Ok(())
        } else {
            Err(ScanError::DuplicateNames(self.duplicates.clone()))
        }
    }
}

/// Normalisiert einen Basisnamen für den toleranten Abgleich (Postel's Law):
/// - Kleinschreibung (`to_lowercase`)
/// - Leerzeichen und Bindestriche werden zu Unterstrichen (`_`)
pub fn normalize_stem(stem: &str) -> String {
    stem.chars()
        .map(|ch| match ch {
            ' ' | '-' => '_',
            other => other,
        })
        .collect::<String>()
        .to_lowercase()
}

/// Entfernt eine gewünschte Dateiendung (z. B. `".taxo"` oder `"taxo"`)
/// unabhängig von Groß-/Kleinschreibung am Ende eines Dateinamens.
///
/// Gibt `None` zurück, wenn der Dateiname nicht auf die Endung endet oder der
/// verbleibende Basisname leer wäre (z. B. bei einer Datei namens `".taxo"`).
pub fn strip_extension<'a>(file_name: &'a str, extension: &str) -> Option<&'a str> {
    let ext_with_dot = if extension.starts_with('.') {
        extension.to_string()
    } else {
        format!(".{extension}")
    };

    let name_len = file_name.len();
    let ext_len = ext_with_dot.len();

    if name_len <= ext_len {
        return None;
    }

    let split_at = name_len - ext_len;
    if !file_name.is_char_boundary(split_at) {
        return None;
    }

    let (stem, suffix) = file_name.split_at(split_at);
    if suffix.eq_ignore_ascii_case(&ext_with_dot) && !stem.is_empty() {
        Some(stem)
    } else {
        None
    }
}

/// Durchsucht `root` rekursiv nach allen Dateien mit der angegebenen `extension`
/// (case-insensitive, z. B. `".taxo"`) und prüft alle Basisnamen projektweit
/// auf Eindeutigkeit.
///
/// Versteckte Unterordner (beginnend mit `.`, wie `.git`) werden übersprungen.
pub fn scan_directory(root: &Path, extension: &str) -> Result<ScanResult, ScanError> {
    if !root.is_dir() {
        return Err(ScanError::NotADirectory(root.to_path_buf()));
    }

    let mut files = Vec::new();
    collect_files_recursive(root, extension, &mut files)?;

    // Deterministische Sortierung unabhängig vom Betriebssystem/Dateisystem.
    files.sort_by(|a, b| a.path.cmp(&b.path));

    let duplicates = find_duplicates(&files);
    Ok(ScanResult { files, duplicates })
}

fn collect_files_recursive(
    dir: &Path,
    extension: &str,
    files: &mut Vec<ScannedFile>,
) -> Result<(), ScanError> {
    let entries = fs::read_dir(dir).map_err(|source| ScanError::Io {
        path: dir.to_path_buf(),
        source,
    })?;

    for entry_result in entries {
        let entry = entry_result.map_err(|source| ScanError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(|source| ScanError::Io {
            path: path.clone(),
            source,
        })?;

        let file_name = entry.file_name();
        let Some(name_str) = file_name.to_str() else {
            continue;
        };

        if file_type.is_dir() {
            // Versteckte Verzeichnisse (z. B. `.git`, `.zed`) überspringen.
            if name_str.starts_with('.') {
                continue;
            }
            collect_files_recursive(&path, extension, files)?;
        } else if file_type.is_file()
            && let Some(stem) = strip_extension(name_str, extension)
        {
            files.push(ScannedFile {
                path,
                stem: stem.to_string(),
                normalized_name: normalize_stem(stem),
            });
        }
    }

    Ok(())
}

fn find_duplicates(files: &[ScannedFile]) -> Vec<DuplicateName> {
    let mut grouped: BTreeMap<&str, Vec<PathBuf>> = BTreeMap::new();
    for file in files {
        grouped
            .entry(&file.normalized_name)
            .or_default()
            .push(file.path.clone());
    }

    grouped
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|(normalized_name, paths)| DuplicateName {
            normalized_name: normalized_name.to_string(),
            paths,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    /// Kleiner RAII-Hilfstyp für temporäre Test-Ordner: räumt beim `Drop` automatisch auf.
    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "taxo_test_{label}_{}_{}",
                std::process::id(),
                id
            ));
            fs::create_dir_all(&path).expect("Temporärer Testordner sollte anlegbar sein");
            Self { path }
        }

        fn create_file(&self, relative: &str) -> PathBuf {
            let full = self.path.join(relative);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent).expect("Unterordner sollte anlegbar sein");
            }
            fs::write(&full, "").expect("Testdatei sollte schreibbar sein");
            full
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn normalizes_stems_tolerantly() {
        assert_eq!(normalize_stem("Quercus_robur"), "quercus_robur");
        assert_eq!(normalize_stem("Quercus robur"), "quercus_robur");
        assert_eq!(normalize_stem("Quercus-Robur"), "quercus_robur");
        assert_eq!(
            normalize_stem("Quercus_robur_subsp._robur"),
            "quercus_robur_subsp._robur"
        );
        assert_eq!(
            normalize_stem("Olivenöl nativ extra"),
            "olivenöl_nativ_extra"
        );
    }

    #[test]
    fn strips_extension_case_insensitively() {
        assert_eq!(
            strip_extension("Quercus_robur.taxo", ".taxo"),
            Some("Quercus_robur")
        );
        assert_eq!(
            strip_extension("Quercus_robur.TAXO", ".taxo"),
            Some("Quercus_robur")
        );
        assert_eq!(
            strip_extension("Quercus_robur_subsp._robur.Taxo", "taxo"),
            Some("Quercus_robur_subsp._robur")
        );
        assert_eq!(strip_extension("Öl.taxo", ".taxo"), Some("Öl"));
        assert_eq!(strip_extension("Quercus_robur.jpg", ".taxo"), None);
        assert_eq!(strip_extension(".taxo", ".taxo"), None);
    }

    #[test]
    fn scans_recursively_and_skips_hidden_dirs_and_other_files() {
        let tmp = TempDir::new("recursive");
        tmp.create_file("Fagaceae/Quercus_robur.taxo");
        tmp.create_file("Fagaceae/Quercus_robur.habitus.jpg");
        tmp.create_file("Amaryllidaceae/unterordner/Haemanthus_albiflos.TAXO");
        tmp.create_file("README.md");
        tmp.create_file(".git/ignored.taxo");

        let result = scan_directory(&tmp.path, ".taxo").expect("Scan sollte erfolgreich sein");

        assert!(!result.has_duplicates());
        assert!(result.ensure_unique().is_ok());

        let stems: Vec<&str> = result.files.iter().map(|f| f.stem.as_str()).collect();
        assert_eq!(stems, vec!["Haemanthus_albiflos", "Quercus_robur"]);
    }

    #[test]
    fn detects_duplicate_normalized_names_across_subfolders() {
        let tmp = TempDir::new("duplicates");
        let path_a = tmp.create_file("wald/Quercus_robur.taxo");
        let path_b = tmp.create_file("park/quercus-robur.TAXO");
        tmp.create_file("zimmer/Haemanthus_albiflos.taxo");

        let result = scan_directory(&tmp.path, ".taxo").expect("Scan sollte klappen");

        assert!(result.has_duplicates());
        assert_eq!(result.duplicates.len(), 1);
        assert_eq!(result.duplicates[0].normalized_name, "quercus_robur");
        assert_eq!(result.duplicates[0].paths.len(), 2);
        assert!(result.duplicates[0].paths.contains(&path_a));
        assert!(result.duplicates[0].paths.contains(&path_b));

        assert!(matches!(
            result.ensure_unique(),
            Err(ScanError::DuplicateNames(_))
        ));
    }

    #[test]
    fn errors_when_root_is_not_a_directory() {
        let missing = Path::new("dieser_ordner_existiert_nicht_12345");
        let err = scan_directory(missing, ".taxo").expect_err("Muss fehlschlagen");
        assert!(matches!(err, ScanError::NotADirectory(_)));
    }

    #[test]
    fn scans_real_examples_directory() {
        let examples_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
        let result =
            scan_directory(&examples_dir, ".taxo").expect("examples/-Ordner sollte scanbar sein");

        assert!(!result.has_duplicates());
        assert_eq!(result.files.len(), 5);

        let names: Vec<&str> = result
            .files
            .iter()
            .map(|f| f.normalized_name.as_str())
            .collect();
        assert_eq!(
            names,
            vec![
                "garam_masala",
                "haemanthus_albiflos",
                "olivenoel_nativ_extra",
                "quercus_robur",
                "taxolang_kern",
            ]
        );
    }
}

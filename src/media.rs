//! Case-insensitive Medien-Zuordnung (Rechts-nach-links-Parsing) und
//! Metadaten-Vererbungskette für TaxoLang.
//!
//! Grundsatz aus CONSTITUTION.md: Es werden keinerlei eingebettete Binärdaten
//! (EXIF/IPTC/XMP) aus Bildern gelesen. Alle Bildmetadaten stammen ausschließlich
//! aus der `.profile.toml` und dem YAML-Frontmatter (`media:`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::frontmatter::Metadata;
use crate::scanner::normalize_stem;

/// Unterstützte Bild-Dateiendungen (case-insensitive abgeglichen).
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "gif", "tif", "tiff", "avif", "heic", "svg",
];

/// Strukturierte Bildmetadaten aus Profil-Defaults und YAML-Frontmatter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct MediaMetadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
}

impl MediaMetadata {
    /// Kombiniert diese allgemeineren Metadaten mit spezifischeren Werten.
    ///
    /// Jedes gesetzte Feld in `specific` überschreibt das entsprechende Feld
    /// in `self`; nicht gesetzte Felder bleiben erhalten.
    pub fn overlay(&self, specific: &Self) -> Self {
        Self {
            author: specific.author.clone().or_else(|| self.author.clone()),
            license: specific.license.clone().or_else(|| self.license.clone()),
            date: specific.date.clone().or_else(|| self.date.clone()),
            source: specific.source.clone().or_else(|| self.source.clone()),
            caption: specific.caption.clone().or_else(|| self.caption.clone()),
        }
    }

    /// Liefert alle fehlenden Felder aus `required_fields` zurück.
    pub fn missing_required_fields<'a>(&self, required_fields: &'a [String]) -> Vec<&'a str> {
        required_fields
            .iter()
            .filter_map(|field| {
                let present = match field.to_ascii_lowercase().as_str() {
                    "author" => self.author.as_deref().is_some_and(|v| !v.is_empty()),
                    "license" => self.license.as_deref().is_some_and(|v| !v.is_empty()),
                    "date" => self.date.as_deref().is_some_and(|v| !v.is_empty()),
                    "source" => self.source.as_deref().is_some_and(|v| !v.is_empty()),
                    "caption" => self.caption.as_deref().is_some_and(|v| !v.is_empty()),
                    _ => true,
                };
                if present { None } else { Some(field.as_str()) }
            })
            .collect()
    }

    /// Ersetzt fehlende Pflichtfelder durch den konfigurierten Platzhalter
    /// (z. B. `"unknown"`) für saubere Datenexporte.
    pub fn with_missing_fallback(&self, required_fields: &[String], fallback: &str) -> Self {
        let mut result = self.clone();
        for field in required_fields {
            match field.to_ascii_lowercase().as_str() {
                "author" if result.author.as_deref().is_none_or(str::is_empty) => {
                    result.author = Some(fallback.to_string());
                }
                "license" if result.license.as_deref().is_none_or(str::is_empty) => {
                    result.license = Some(fallback.to_string());
                }
                "date" if result.date.as_deref().is_none_or(str::is_empty) => {
                    result.date = Some(fallback.to_string());
                }
                "source" if result.source.as_deref().is_none_or(str::is_empty) => {
                    result.source = Some(fallback.to_string());
                }
                "caption" if result.caption.as_deref().is_none_or(str::is_empty) => {
                    result.caption = Some(fallback.to_string());
                }
                _ => {}
            }
        }
        result
    }

    /// Extrahiert Bildmetadaten aus einem JSON/YAML-Objekt (z. B. `media.default`).
    fn from_value_object(value: &Value) -> Self {
        let Some(map) = value.as_object() else {
            return Self::default();
        };

        Self {
            author: extract_scalar_field(map, "author"),
            license: extract_scalar_field(map, "license"),
            date: extract_scalar_field(map, "date"),
            source: extract_scalar_field(map, "source"),
            caption: extract_scalar_field(map, "caption"),
        }
    }
}

/// Zerlegte Bestandteile eines Bilddateinamens (`<basis>.<suffix>[.<nummer>].<ext>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedMediaName {
    /// Ursprünglicher Basisname vor dem Suffix (darf Punkte wie `subsp.` enthalten).
    pub base_name: String,
    /// Normalisierter Basisname für den Abgleich mit `.taxo`-Dateien.
    pub normalized_base: String,
    /// Normalisiertes Bild-Suffix in Kleinschreibung (z. B. `"habitus"`, `"blossom"`).
    pub suffix: String,
    /// Optionale laufende Nummer bei mehreren Bildern desselben Suffixes.
    pub number: Option<u32>,
    /// Schlüssel im `media:`-Frontmatter (z. B. `"habitus"` oder `"blossom.1"`).
    pub key: String,
    /// Normalisierte Dateiendung in Kleinschreibung (z. B. `"jpg"`).
    pub extension: String,
}

/// Ein einem Dokument zugeordnetes Medium inkl. aufgelöster Metadaten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MediaItem {
    /// Pfad zur Bilddatei.
    pub path: PathBuf,
    /// Dateiname (ohne Ordnerpfad).
    pub file_name: String,
    /// Normalisiertes Suffix (z. B. `"habitus"` oder `"blossom"`).
    pub suffix: String,
    /// Optionale Nummer (z. B. `Some(1)` bei `blossom.1`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// Eindeutiger Medien-Schlüssel (z. B. `"habitus"` oder `"blossom.1"`).
    pub key: String,
    /// Normalisierte Dateiendung (z. B. `"jpg"`).
    pub extension: String,
    /// Aufgelöste Metadaten entlang der 3-stufigen Vererbungskette.
    pub metadata: MediaMetadata,
}

/// Prüft case-insensitive, ob eine Endung zu den unterstützten Bildformaten gehört.
pub fn is_image_extension(ext: &str) -> bool {
    IMAGE_EXTENSIONS
        .iter()
        .any(|known| known.eq_ignore_ascii_case(ext))
}

/// Parst einen Bilddateinamen **von rechts nach links**:
/// `<basisname>.<suffix>[.<nummer>].<ext>`
///
/// Durch das Rechts-nach-links-Verfahren brechen Punkte im Basisnamen
/// (z. B. `Quercus_robur_subsp._robur.blossom.1.JPG`) die Erkennung nicht.
pub fn parse_media_filename(file_name: &str) -> Option<ParsedMediaName> {
    // 1. Rechts außen: Bildendung
    let (rest, ext_raw) = file_name.rsplit_once('.')?;
    if !is_image_extension(ext_raw) {
        return None;
    }
    let extension = ext_raw.to_ascii_lowercase();

    // 2. Nächstes Segment von rechts: entweder Nummer oder direkt das Suffix
    let (before_last, last_segment) = rest.rsplit_once('.')?;
    if last_segment.is_empty() {
        return None;
    }

    let (base_name, suffix_raw, number) = if last_segment.chars().all(|ch| ch.is_ascii_digit()) {
        let parsed_number = last_segment.parse::<u32>().ok()?;
        let (base, suffix) = before_last.rsplit_once('.')?;
        (base, suffix, Some(parsed_number))
    } else {
        (before_last, last_segment, None)
    };

    if base_name.is_empty() || suffix_raw.is_empty() {
        return None;
    }

    let suffix = suffix_raw.to_lowercase();
    let key = match number {
        Some(n) => format!("{suffix}.{n}"),
        None => suffix.clone(),
    };

    Some(ParsedMediaName {
        base_name: base_name.to_string(),
        normalized_base: normalize_stem(base_name),
        suffix,
        number,
        key,
        extension,
    })
}

/// Löst Bildmetadaten entlang der Vererbungskette auf:
/// 1. Sammlungsvorgaben aus `.profile.toml` (`profile_defaults`)
/// 2. Dateiebene `media.default` im YAML-Frontmatter
/// 3. Suffix-Ebene `media.<suffix>` (z. B. `media.blossom`)
/// 4. Einzelbild-Ebene `media.<suffix>.<nummer>` (z. B. `media.blossom.1`)
pub fn resolve_media_metadata(
    doc_meta: &Metadata,
    profile_defaults: &MediaMetadata,
    suffix: &str,
    number: Option<u32>,
) -> MediaMetadata {
    let mut resolved = profile_defaults.clone();

    let Some(media_map) = doc_meta.get("media").and_then(Value::as_object) else {
        return resolved;
    };

    // Stufe 2: media.default (Dateiebene)
    if let Some(default_val) = get_case_insensitive(media_map, "default") {
        let file_defaults = MediaMetadata::from_value_object(default_val);
        resolved = resolved.overlay(&file_defaults);
    }

    // Stufe 3a: media.<suffix> (z. B. `media.habitus` oder gemeinsame Werte für `media.blossom`)
    if let Some(suffix_val) = get_case_insensitive(media_map, suffix) {
        let suffix_meta = MediaMetadata::from_value_object(suffix_val);
        resolved = resolved.overlay(&suffix_meta);

        // Toleranz: Falls nummerierte Einträge verschachtelt unter `media.blossom.<n>` stehen
        if let Some(n) = number
            && let Some(nested_map) = suffix_val.as_object()
            && let Some(nested_num_val) = nested_map.get(&n.to_string())
        {
            let nested_meta = MediaMetadata::from_value_object(nested_num_val);
            resolved = resolved.overlay(&nested_meta);
        }
    }

    // Stufe 3b: media.<suffix>.<nummer> als flacher Key (Standard-Schreibweise wie `blossom.1:`)
    if let Some(n) = number {
        let numbered_key = format!("{suffix}.{n}");
        if let Some(item_val) = get_case_insensitive(media_map, &numbered_key) {
            let item_meta = MediaMetadata::from_value_object(item_val);
            resolved = resolved.overlay(&item_meta);
        }
    }

    resolved
}

/// Sucht im selben Ordner wie `document_path` nach allen zugehörigen Bildern
/// und löst deren Metadaten entlang der Vererbungskette auf.
pub fn find_media_for_document(
    document_path: &Path,
    document_stem: &str,
    doc_meta: &Metadata,
    profile_defaults: &MediaMetadata,
) -> Result<Vec<MediaItem>, io::Error> {
    let parent_dir = match document_path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };

    let target_normalized_base = normalize_stem(document_stem);
    let mut items = Vec::new();

    for entry_result in fs::read_dir(parent_dir)? {
        let entry = entry_result?;
        let file_type = entry.file_type()?;
        if !file_type.is_file() {
            continue;
        }

        let file_name = entry.file_name();
        let Some(name_str) = file_name.to_str() else {
            continue;
        };

        let Some(parsed) = parse_media_filename(name_str) else {
            continue;
        };

        if parsed.normalized_base != target_normalized_base {
            continue;
        }

        let metadata =
            resolve_media_metadata(doc_meta, profile_defaults, &parsed.suffix, parsed.number);

        items.push(MediaItem {
            path: entry.path(),
            file_name: name_str.to_string(),
            suffix: parsed.suffix,
            number: parsed.number,
            key: parsed.key,
            extension: parsed.extension,
            metadata,
        });
    }

    // Deterministische Sortierung nach Suffix, Nummer und Dateipfad.
    items.sort_by(|a, b| {
        a.suffix
            .cmp(&b.suffix)
            .then_with(|| a.number.cmp(&b.number))
            .then_with(|| a.path.cmp(&b.path))
    });

    Ok(items)
}

fn get_case_insensitive<'a>(
    map: &'a serde_json::Map<String, Value>,
    target_key: &str,
) -> Option<&'a Value> {
    map.get(target_key).or_else(|| {
        map.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(target_key))
            .map(|(_, v)| v)
    })
}

fn extract_scalar_field(map: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
    let value = get_case_insensitive(map, key)?;
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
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
                "taxo_media_test_{label}_{}_{}",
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
    fn parses_standard_and_numbered_media_filenames() {
        let habitus = parse_media_filename("Quercus_robur.habitus.jpg")
            .expect("Standard-Bildname sollte parsebar sein");
        assert_eq!(habitus.base_name, "Quercus_robur");
        assert_eq!(habitus.normalized_base, "quercus_robur");
        assert_eq!(habitus.suffix, "habitus");
        assert_eq!(habitus.number, None);
        assert_eq!(habitus.key, "habitus");
        assert_eq!(habitus.extension, "jpg");

        let blossom = parse_media_filename("Quercus_robur.blossom.1.jpg")
            .expect("Nummeriertes Bild sollte parsebar sein");
        assert_eq!(blossom.base_name, "Quercus_robur");
        assert_eq!(blossom.suffix, "blossom");
        assert_eq!(blossom.number, Some(1));
        assert_eq!(blossom.key, "blossom.1");
    }

    #[test]
    fn parses_right_to_left_with_dots_in_base_name_and_mixed_case() {
        let parsed = parse_media_filename("Quercus_robur_subsp._robur.BLOSSOM.2.JPG")
            .expect("Punkt in subsp. darf Suffix-Erkennung nicht brechen");
        assert_eq!(parsed.base_name, "Quercus_robur_subsp._robur");
        assert_eq!(parsed.normalized_base, "quercus_robur_subsp._robur");
        assert_eq!(parsed.suffix, "blossom");
        assert_eq!(parsed.number, Some(2));
        assert_eq!(parsed.key, "blossom.2");
        assert_eq!(parsed.extension, "jpg");

        let spaces = parse_media_filename("Quercus robur subsp. robur.HABITUS.JPEG")
            .expect("Leerzeichen und Punkt im Basisnamen sollten klappen");
        assert_eq!(spaces.normalized_base, "quercus_robur_subsp._robur");
        assert_eq!(spaces.suffix, "habitus");
        assert_eq!(spaces.number, None);
        assert_eq!(spaces.extension, "jpeg");
    }

    #[test]
    fn rejects_non_media_or_suffixless_filenames() {
        assert_eq!(parse_media_filename("Quercus_robur.taxo"), None);
        assert_eq!(parse_media_filename("Quercus_robur.jpg"), None);
        assert_eq!(parse_media_filename("Quercus_robur.1.jpg"), None);
        assert_eq!(parse_media_filename(".habitus.jpg"), None);
        assert_eq!(parse_media_filename("README.md"), None);
    }

    #[test]
    fn resolves_metadata_inheritance_chain_on_quercus_robur_example() {
        let doc = crate::parse_document(include_str!("../examples/Quercus_robur.taxo"))
            .expect("Quercus_robur.taxo sollte parsebar sein");

        let profile_defaults = MediaMetadata {
            author: Some("Profil-Standardautor".to_string()),
            license: Some("CC-BY 4.0".to_string()),
            source: Some("Eigene Sammlung".to_string()),
            ..MediaMetadata::default()
        };

        // `habitus`: erbt author/license von media.default, source vom Profil,
        // und ergänzt date/caption aus media.habitus.
        let habitus = resolve_media_metadata(&doc.meta, &profile_defaults, "habitus", None);
        assert_eq!(habitus.author.as_deref(), Some("Max Mustermann"));
        assert_eq!(habitus.license.as_deref(), Some("CC-BY-SA 4.0"));
        assert_eq!(habitus.source.as_deref(), Some("Eigene Sammlung"));
        assert_eq!(habitus.date.as_deref(), Some("2026-05-12"));
        assert_eq!(
            habitus.caption.as_deref(),
            Some("Alte Stieleiche am Rand des Elbe-Auenwaldes")
        );

        // `blossom.1`: überschreibt alles auf Einzelbild-Ebene.
        let blossom1 = resolve_media_metadata(&doc.meta, &profile_defaults, "blossom", Some(1));
        assert_eq!(blossom1.author.as_deref(), Some("Archiv / Fremdfoto"));
        assert_eq!(blossom1.license.as_deref(), Some("CC0"));
        assert_eq!(
            blossom1.source.as_deref(),
            Some("https://commons.wikimedia.org/")
        );
        assert_eq!(blossom1.date.as_deref(), Some("um 2020"));
        assert_eq!(
            blossom1.caption.as_deref(),
            Some("Männliche Kätzchen im Frühjahr")
        );

        // Unbekanntes Suffix `leaf`: fällt sauber auf media.default + Profil-Default zurück.
        let leaf = resolve_media_metadata(&doc.meta, &profile_defaults, "leaf", None);
        assert_eq!(leaf.author.as_deref(), Some("Max Mustermann"));
        assert_eq!(leaf.license.as_deref(), Some("CC-BY-SA 4.0"));
        assert_eq!(leaf.source.as_deref(), Some("Eigene Sammlung"));
        assert_eq!(leaf.date, None);
    }

    #[test]
    fn finds_only_matching_media_in_same_directory() {
        let tmp = TempDir::new("matching");
        let taxo_content = include_str!("../examples/Quercus_robur.taxo");
        let doc_path = tmp.create_file("Quercus_robur_subsp._robur.taxo", taxo_content);

        // Passende Bilder (unterschiedliche Schreibweisen / Leerzeichen / Bindestriche)
        tmp.create_file("Quercus_robur_subsp._robur.HABITUS.JPG", "");
        tmp.create_file("quercus-robur-subsp.-robur.blossom.1.png", "");
        tmp.create_file("Quercus robur subsp. robur.blossom.2.webp", "");

        // Nicht passende Bilder (anderer Basisname, kein Suffix, oder im Unterordner)
        tmp.create_file("Haemanthus_albiflos.habitus.jpg", "");
        tmp.create_file("Quercus_robur_subsp._robur.jpg", "");
        tmp.create_file("unterordner/Quercus_robur_subsp._robur.leaf.jpg", "");

        let doc = crate::parse_document(taxo_content).expect("Dokument sollte parsebar sein");
        let items = find_media_for_document(
            &doc_path,
            "Quercus_robur_subsp._robur",
            &doc.meta,
            &MediaMetadata::default(),
        )
        .expect("Medien-Scan sollte klappen");

        let keys: Vec<&str> = items.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(keys, vec!["blossom.1", "blossom.2", "habitus"]);

        // Vererbte Metadaten prüfen
        assert_eq!(
            items[0].metadata.author.as_deref(),
            Some("Archiv / Fremdfoto")
        );
        assert_eq!(items[1].metadata.author.as_deref(), Some("Max Mustermann"));
        assert_eq!(items[2].metadata.date.as_deref(), Some("2026-05-12"));
    }
}

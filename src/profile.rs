//! Laden und Auflösen deklarativer Fachprofile (`.profile.toml`).
//!
//! Alle fachspezifischen Regeln (Pflichtfelder, erlaubte Relationen,
//! Bild-Suffixe, Medien-Defaults) stammen ausschließlich aus `.profile.toml`
//! und niemals aus hartkodierter Fachlogik im Core-Parser.

use std::collections::BTreeMap;
use std::env;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::media::MediaMetadata;

/// Eingebettetes Standardprofil für `.taxo`-Dateien (Stufe 4 der Kaskade).
pub const BUILTIN_BIOLOGIE_TOML: &str = include_str!("../profiles/biologie.profile.toml");

/// Eingebettetes Fachprofil für kulinarische Warenkunde.
pub const BUILTIN_WARENKUNDE_TOML: &str = include_str!("../profiles/warenkunde.profile.toml");

/// Eingebettetes Fachprofil für die Screenmaschine (Präsentationen & Wissensräume).
pub const BUILTIN_SCREEN_TOML: &str = include_str!("../profiles/screen.profile.toml");

/// Eingebettetes Fachprofil für den Projekt-Kosmos (GitHub Pages & Evolutionskarte).
pub const BUILTIN_KOSMOS_TOML: &str = include_str!("../profiles/kosmos.profile.toml");

/// Metadaten und eingebetteter TOML-Quelltext eines mitgelieferten Standardprofils.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinProfile {
    /// Kurzer Bezeichner für `taxo init <profil>` (z. B. `"biologie"`).
    pub key: &'static str,
    /// Kurze Beschreibung für `taxo init --list`.
    pub description: &'static str,
    /// Vollständiger, per `include_str!` eingebetteter TOML-Quelltext.
    pub toml: &'static str,
}

const BUILTIN_PROFILES: &[BuiltinProfile] = &[
    BuiltinProfile {
        key: "biologie",
        description: "Biologie (Botanik, Mykologie, Zoologie – Standardprofil für .taxo)",
        toml: BUILTIN_BIOLOGIE_TOML,
    },
    BuiltinProfile {
        key: "warenkunde",
        description: "Kulinarische Warenkunde (Gewürze, Kräuter, Öle, Mischungen & Grundzutaten)",
        toml: BUILTIN_WARENKUNDE_TOML,
    },
    BuiltinProfile {
        key: "screen",
        description: "Screenmaschine (lineare und nicht-lineare Präsentationen & Wissensräume)",
        toml: BUILTIN_SCREEN_TOML,
    },
    BuiltinProfile {
        key: "kosmos",
        description: "Projekt-Kosmos (interaktive Projekt- und Evolutionskarten für GitHub Pages)",
        toml: BUILTIN_KOSMOS_TOML,
    },
];

/// Liefert alle im Binary eingebetteten Standardprofile in fester Reihenfolge.
pub fn builtin_profiles() -> &'static [BuiltinProfile] {
    BUILTIN_PROFILES
}

/// Sucht ein eingebettetes Standardprofil tolerant (case-insensitive) anhand seines Schlüssels.
pub fn find_builtin_profile(name: &str) -> Option<&'static BuiltinProfile> {
    let trimmed = name.trim();
    BUILTIN_PROFILES
        .iter()
        .find(|entry| entry.key.eq_ignore_ascii_case(trimmed))
}

/// Fehler beim Laden oder Parsen einer `.profile.toml`-Datei.
#[derive(Debug)]
pub enum ProfileError {
    /// Eine explizit per `--profile` angegebene Datei existiert nicht.
    NotFound(PathBuf),
    /// Dateisystemfehler beim Lesen einer Profil-Datei.
    Io { path: PathBuf, source: io::Error },
    /// Ungültige TOML-Syntax oder fehlende Struktur in der Profil-Datei.
    InvalidToml {
        source_label: String,
        source: toml::de::Error,
    },
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(path) => {
                write!(f, "Profil-Datei '{}' wurde nicht gefunden", path.display())
            }
            Self::Io { path, source } => {
                write!(
                    f,
                    "Profil-Datei '{}' konnte nicht gelesen werden: {source}",
                    path.display()
                )
            }
            Self::InvalidToml {
                source_label,
                source,
            } => {
                write!(f, "Ungültiges TOML in Profil '{source_label}': {source}")
            }
        }
    }
}

impl std::error::Error for ProfileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::InvalidToml { source, .. } => Some(source),
            Self::NotFound(_) => None,
        }
    }
}

/// Beschreibung eines einzelnen Frontmatter-Feldes im Profil.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FieldSpec {
    /// Datentyp des Feldes (z. B. `"string"`, `"enum"`, `"list"`, `"map"`, `"string_or_int"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_type: Option<String>,
    /// Erlaubte Werte bei `field_type == "enum"`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    /// Gibt an, ob das Feld im Frontmatter zwingend vorhanden sein muss.
    pub required: bool,
}

/// Frontmatter-Regeln eines Fachprofils.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FrontmatterRules {
    /// Alle deklarierten Felder nach Namen sortiert.
    pub fields: BTreeMap<String, FieldSpec>,
}

impl FrontmatterRules {
    /// Liefert alle als Pflichtfeld markierten Feldnamen.
    pub fn required_field_names(&self) -> Vec<&str> {
        self.fields
            .iter()
            .filter(|(_, spec)| spec.required)
            .map(|(name, _)| name.as_str())
            .collect()
    }
}

/// Medien-Regeln und Sammlungsvorgaben eines Fachprofils.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MediaRules {
    /// Bevorzugtes Hauptbild-Suffix (z. B. `"habitus"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hero_suffix: Option<String>,
    /// Erlaubte Bild-Suffixe (leer = keine Einschränkung).
    pub allowed_suffixes: Vec<String>,
    /// Ob Bildmetadaten beim Prüfen eingefordert werden sollen.
    pub require_metadata: bool,
    /// Pflichtfelder für Bildmetadaten (z. B. `["author", "license"]`).
    pub required_fields: Vec<String>,
    /// Platzhalter für fehlende Pflichtfelder im Datenexport (Standard: `"unknown"`).
    pub missing_fallback: String,
    /// Sammlungsvorgaben (Stufe 1 der Medien-Vererbungskette).
    pub defaults: MediaMetadata,
}

impl Default for MediaRules {
    fn default() -> Self {
        Self {
            hero_suffix: None,
            allowed_suffixes: Vec::new(),
            require_metadata: false,
            required_fields: Vec::new(),
            missing_fallback: "unknown".to_string(),
            defaults: MediaMetadata::default(),
        }
    }
}

/// Normalisierte, interne Darstellung eines geladenen Fachprofils.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Profile {
    pub name: String,
    pub file_extension: String,
    pub frontmatter: FrontmatterRules,
    pub media: MediaRules,
    pub allowed_relations: Vec<String>,
    pub alias_types: Vec<String>,
}

/// Herkunft eines aufgelösten Profils innerhalb der 5-Stufen-Kaskade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileSource {
    /// Stufe 1: Explizit über `--profile` angegeben.
    Explicit(PathBuf),
    /// Stufe 2: `.profile.toml` im Projekt- oder übergeordneten Ordner gefunden.
    Directory(PathBuf),
    /// Stufe 3: `.profile.toml` im Benutzer-Konfigurationsverzeichnis gefunden.
    UserConfig(PathBuf),
    /// Stufe 4: Eingebautes Standardprofil passend zur Dateiendung.
    Builtin(&'static str),
}

/// Ergebnis der 5-Stufen-Profil-Auflösung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedProfile {
    /// Ein aktives Fachprofil wurde auf Stufe 1–4 gefunden.
    Loaded {
        profile: Box<Profile>,
        source: ProfileSource,
    },
    /// Stufe 5: Kein passendes Profil gefunden – reiner Syntax-Modus mit Hinweis.
    SyntaxOnly { warning: String },
}

impl ResolvedProfile {
    /// Liefert eine Referenz auf das geladene Profil, falls vorhanden.
    pub fn profile(&self) -> Option<&Profile> {
        match self {
            Self::Loaded { profile, .. } => Some(profile),
            Self::SyntaxOnly { .. } => None,
        }
    }
}

impl Profile {
    /// Lädt und normalisiert eine `.profile.toml`-Datei von der Festplatte.
    pub fn from_file(path: &Path) -> Result<Self, ProfileError> {
        if !path.is_file() {
            return Err(ProfileError::NotFound(path.to_path_buf()));
        }

        let content = fs::read_to_string(path).map_err(|source| ProfileError::Io {
            path: path.to_path_buf(),
            source,
        })?;

        Self::from_toml_str(&content, &path.display().to_string())
    }

    /// Parst einen TOML-String in ein generisches [`Profile`].
    ///
    /// Unterstützt tolerant sowohl das ausführliche Schema (`[frontmatter.fields]`,
    /// `[relations]`, `[aliases]`) als auch das kompakte Schema (`[frontmatter]`,
    /// `[sigils.relations]`, `[sigils.names]`).
    pub fn from_toml_str(content: &str, source_label: &str) -> Result<Self, ProfileError> {
        let root: toml::Value =
            toml::from_str(content).map_err(|source| ProfileError::InvalidToml {
                source_label: source_label.to_string(),
                source,
            })?;

        let profile_table = root.get("profile").and_then(toml::Value::as_table);

        let name = profile_table
            .and_then(|t| t.get("name"))
            .and_then(toml::Value::as_str)
            .unwrap_or("unnamed")
            .to_string();

        let file_extension = profile_table
            .and_then(|t| t.get("file_extension"))
            .and_then(toml::Value::as_str)
            .unwrap_or(".taxo")
            .to_string();

        let frontmatter = parse_frontmatter_rules(&root);
        let media = parse_media_rules(&root);
        let allowed_relations = parse_allowed_relations(&root);
        let alias_types = parse_alias_types(&root);

        Ok(Self {
            name,
            file_extension,
            frontmatter,
            media,
            allowed_relations,
            alias_types,
        })
    }

    /// Lädt das per `include_str!` eingebettete Biologie-Standardprofil.
    pub fn builtin_biologie() -> Self {
        Self::from_toml_str(BUILTIN_BIOLOGIE_TOML, "builtin:biologie")
            .expect("Eingebettetes biologie.profile.toml muss immer gültiges TOML sein")
    }
}

/// Löst das aktive Fachprofil entlang der 5-Stufen-Kaskade aus `docs/SPEC.md` auf:
/// 1. Explizite Angabe (`explicit_profile`, z. B. `--profile`)
/// 2. `.profile.toml` im Startordner oder rekursiv in übergeordneten Ordnern
/// 3. `.profile.toml` im Benutzer-Konfigurationsverzeichnis
/// 4. Eingebautes Standardprofil passend zur Dateiendung (`.taxo` → Biologie)
/// 5. Reiner Syntax-Modus mit Hinweis
pub fn resolve_profile(
    explicit_profile: Option<&Path>,
    search_start: &Path,
    file_extension: &str,
) -> Result<ResolvedProfile, ProfileError> {
    let user_config_dir = default_user_config_dir();
    resolve_profile_with_config_dir(
        explicit_profile,
        search_start,
        file_extension,
        user_config_dir.as_deref(),
    )
}

/// Testbare Variante von [`resolve_profile`] mit explizit übergebenem
/// Benutzer-Konfigurationsverzeichnis.
pub fn resolve_profile_with_config_dir(
    explicit_profile: Option<&Path>,
    search_start: &Path,
    file_extension: &str,
    user_config_dir: Option<&Path>,
) -> Result<ResolvedProfile, ProfileError> {
    // Stufe 1: Explizite Angabe (--profile)
    if let Some(explicit_path) = explicit_profile {
        let profile = Profile::from_file(explicit_path)?;
        return Ok(ResolvedProfile::Loaded {
            profile: Box::new(profile),
            source: ProfileSource::Explicit(explicit_path.to_path_buf()),
        });
    }

    // Stufe 2: `.profile.toml` im aktuellen Ordner oder rekursiv nach oben
    let start_dir = if search_start.is_file() {
        search_start.parent().unwrap_or(search_start)
    } else {
        search_start
    };

    for ancestor in start_dir.ancestors() {
        let candidate = ancestor.join(".profile.toml");
        if candidate.is_file() {
            let profile = Profile::from_file(&candidate)?;
            return Ok(ResolvedProfile::Loaded {
                profile: Box::new(profile),
                source: ProfileSource::Directory(candidate),
            });
        }
    }

    // Stufe 3: Benutzer-Konfigurationsverzeichnis (z. B. %APPDATA%/taxo/.profile.toml)
    if let Some(config_dir) = user_config_dir {
        let candidate = config_dir.join(".profile.toml");
        if candidate.is_file() {
            let profile = Profile::from_file(&candidate)?;
            return Ok(ResolvedProfile::Loaded {
                profile: Box::new(profile),
                source: ProfileSource::UserConfig(candidate),
            });
        }
    }

    // Stufe 4: Eingebautes Standardprofil passend zur Dateiendung
    if matches_extension(file_extension, ".taxo") {
        return Ok(ResolvedProfile::Loaded {
            profile: Box::new(Profile::builtin_biologie()),
            source: ProfileSource::Builtin("biologie"),
        });
    }

    // Stufe 5: Reiner Syntax-Modus
    Ok(ResolvedProfile::SyntaxOnly {
        warning: format!(
            "Kein passendes Fachprofil für Dateiendung '{file_extension}' gefunden – nutze reinen Syntax-Modus."
        ),
    })
}

/// Ermittelt das plattformübliche Benutzer-Konfigurationsverzeichnis für `taxo`.
fn default_user_config_dir() -> Option<PathBuf> {
    if let Some(app_data) = env::var_os("APPDATA") {
        return Some(PathBuf::from(app_data).join("taxo"));
    }
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(xdg).join("taxo"));
    }
    env::var_os("HOME").map(|home| PathBuf::from(home).join(".config").join("taxo"))
}

fn matches_extension(actual: &str, expected_with_dot: &str) -> bool {
    let normalized = if actual.starts_with('.') {
        actual.to_string()
    } else {
        format!(".{actual}")
    };
    normalized.eq_ignore_ascii_case(expected_with_dot)
}

fn parse_frontmatter_rules(root: &toml::Value) -> FrontmatterRules {
    let mut fields = BTreeMap::new();

    if let Some(fm) = root.get("frontmatter").and_then(toml::Value::as_table) {
        // Variante A (biologie.profile.toml): [frontmatter.fields]
        if let Some(field_table) = fm.get("fields").and_then(toml::Value::as_table) {
            for (name, spec_val) in field_table {
                let spec_table = spec_val.as_table();
                let field_type = spec_table
                    .and_then(|t| t.get("type"))
                    .and_then(toml::Value::as_str)
                    .map(str::to_string);
                let values = spec_table
                    .and_then(|t| t.get("values"))
                    .map(extract_string_array)
                    .unwrap_or_default();
                let required = spec_table
                    .and_then(|t| t.get("required"))
                    .and_then(toml::Value::as_bool)
                    .unwrap_or(false);

                fields.insert(
                    name.clone(),
                    FieldSpec {
                        field_type,
                        values,
                        required,
                    },
                );
            }
        }

        // Variante B (warenkunde.profile.toml): required = [...], optional = [...]
        if let Some(req_val) = fm.get("required") {
            for name in extract_string_array(req_val) {
                fields.entry(name).or_default().required = true;
            }
        }
        if let Some(opt_val) = fm.get("optional") {
            for name in extract_string_array(opt_val) {
                fields.entry(name).or_default();
            }
        }
    }

    // Optional: Enum-Werte aus `[taxonomy]` (z. B. `kind_field = "kind"`, `allowed_kinds = [...]`)
    if let Some(tax) = root.get("taxonomy").and_then(toml::Value::as_table)
        && let Some(kind_field) = tax.get("kind_field").and_then(toml::Value::as_str)
        && let Some(allowed) = tax.get("allowed_kinds")
    {
        let values = extract_string_array(allowed);
        if !values.is_empty() {
            let entry = fields.entry(kind_field.to_string()).or_default();
            if entry.field_type.is_none() {
                entry.field_type = Some("enum".to_string());
            }
            if entry.values.is_empty() {
                entry.values = values;
            }
        }
    }

    FrontmatterRules { fields }
}

fn parse_media_rules(root: &toml::Value) -> MediaRules {
    let Some(media) = root.get("media").and_then(toml::Value::as_table) else {
        return MediaRules::default();
    };

    let hero_suffix = media
        .get("hero_suffix")
        .and_then(toml::Value::as_str)
        .map(str::to_lowercase);

    let allowed_suffixes = media
        .get("allowed_suffixes")
        .or_else(|| media.get("suffixes"))
        .map(extract_string_array)
        .unwrap_or_default()
        .into_iter()
        .map(|s| s.to_lowercase())
        .collect();

    let require_metadata = media
        .get("require_metadata")
        .or_else(|| media.get("require_attribution"))
        .and_then(toml::Value::as_bool)
        .unwrap_or(false);

    let mut required_fields = media
        .get("required_fields")
        .map(extract_string_array)
        .unwrap_or_default();

    if require_metadata && required_fields.is_empty() {
        required_fields = vec!["author".to_string(), "license".to_string()];
    }

    let missing_fallback = media
        .get("missing_fallback")
        .and_then(toml::Value::as_str)
        .unwrap_or("unknown")
        .to_string();

    let defaults = MediaMetadata {
        author: media
            .get("default_author")
            .and_then(toml::Value::as_str)
            .map(str::to_string),
        license: media
            .get("default_license")
            .and_then(toml::Value::as_str)
            .map(str::to_string),
        date: media
            .get("default_date")
            .and_then(toml::Value::as_str)
            .map(str::to_string),
        source: media
            .get("default_source")
            .and_then(toml::Value::as_str)
            .map(str::to_string),
        caption: None,
    };

    MediaRules {
        hero_suffix,
        allowed_suffixes,
        require_metadata,
        required_fields,
        missing_fallback,
        defaults,
    }
}

fn parse_allowed_relations(root: &toml::Value) -> Vec<String> {
    if let Some(val) = root.get("relations").and_then(|r| r.get("allowed_types")) {
        return extract_string_array(val);
    }
    if let Some(val) = root
        .get("sigils")
        .and_then(|s| s.get("relations"))
        .and_then(|r| r.get("allowed"))
    {
        return extract_string_array(val);
    }
    Vec::new()
}

fn parse_alias_types(root: &toml::Value) -> Vec<String> {
    if let Some(val) = root.get("aliases").and_then(|a| a.get("special_types")) {
        return extract_string_array(val);
    }
    if let Some(val) = root
        .get("sigils")
        .and_then(|s| s.get("names"))
        .and_then(|n| n.get("qualifiers"))
    {
        return extract_string_array(val);
    }
    Vec::new()
}

fn extract_string_array(value: &toml::Value) -> Vec<String> {
    value
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(toml::Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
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
                "taxo_profile_test_{label}_{}_{}",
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
    fn loads_embedded_biologie_profile() {
        let profile = Profile::builtin_biologie();

        assert_eq!(profile.name, "TaxoLang Biologie");
        assert_eq!(profile.file_extension, ".taxo");
        assert_eq!(profile.frontmatter.required_field_names(), vec!["rank"]);
        assert!(
            profile.frontmatter.fields["rank"]
                .values
                .contains(&"species".to_string())
        );
        assert_eq!(profile.media.hero_suffix.as_deref(), Some("habitus"));
        assert!(profile.media.require_metadata);
        assert_eq!(profile.media.required_fields, vec!["author", "license"]);
        assert_eq!(profile.media.missing_fallback, "unknown");
        assert!(
            profile
                .media
                .allowed_suffixes
                .contains(&"blossom".to_string())
        );
        assert!(
            profile
                .allowed_relations
                .contains(&"Mykorrhiza".to_string())
        );
        assert_eq!(profile.alias_types, vec!["syn", "bas"]);
    }

    #[test]
    fn loads_warenkunde_profile_from_repository() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("profiles")
            .join("warenkunde.profile.toml");
        let profile = Profile::from_file(&path).expect("warenkunde.profile.toml sollte laden");

        assert_eq!(profile.name, "warenkunde");
        assert_eq!(profile.file_extension, ".taxo");
        assert_eq!(
            profile.frontmatter.required_field_names(),
            vec!["kind", "lang"]
        );
        assert!(
            profile.frontmatter.fields["kind"]
                .values
                .contains(&"blend".to_string())
        );
        assert!(profile.media.require_metadata);
        assert!(
            profile
                .media
                .allowed_suffixes
                .contains(&"spice".to_string())
        );
        assert!(
            profile
                .allowed_relations
                .contains(&"Bestandteil".to_string())
        );
        assert!(profile.alias_types.contains(&"syn".to_string()));
    }

    #[test]
    fn resolves_all_five_cascade_levels() {
        let tmp = TempDir::new("cascade");
        let work_root = tmp.path.join("collection");
        let nested_dir = work_root.join("sub").join("deep");
        fs::create_dir_all(&nested_dir).expect("Unterordner anlegbar");

        let user_config = tmp.path.join("user_config");
        fs::create_dir_all(&user_config).expect("Config-Ordner anlegbar");

        let explicit_file = tmp.create_file(
            "custom.profile.toml",
            "[profile]\nname = \"Explizit\"\nfile_extension = \".taxo\"\n",
        );

        // Stufe 5: Reiner Syntax-Modus (fremde Endung, keine lokalen/User-Profile)
        let level5 =
            resolve_profile_with_config_dir(None, &nested_dir, ".notes", Some(&user_config))
                .expect("Stufe 5 sollte klappen");
        assert!(matches!(level5, ResolvedProfile::SyntaxOnly { .. }));

        // Stufe 4: Eingebautes Standardprofil für .taxo
        let level4 =
            resolve_profile_with_config_dir(None, &nested_dir, ".taxo", Some(&user_config))
                .expect("Stufe 4 sollte klappen");
        assert!(matches!(
            level4,
            ResolvedProfile::Loaded {
                source: ProfileSource::Builtin("biologie"),
                ..
            }
        ));

        // Stufe 3: Benutzer-Konfigurationsverzeichnis
        tmp.create_file(
            "user_config/.profile.toml",
            "[profile]\nname = \"UserConfig\"\nfile_extension = \".taxo\"\n",
        );
        let level3 =
            resolve_profile_with_config_dir(None, &nested_dir, ".taxo", Some(&user_config))
                .expect("Stufe 3 sollte klappen");
        assert!(matches!(
            level3,
            ResolvedProfile::Loaded {
                ref profile,
                source: ProfileSource::UserConfig(_),
            } if profile.name == "UserConfig"
        ));

        // Stufe 2: `.profile.toml` im übergeordneten Sammlungsordner schlägt Stufe 3
        tmp.create_file(
            "collection/.profile.toml",
            "[profile]\nname = \"Sammlung\"\nfile_extension = \".taxo\"\n",
        );
        let level2 =
            resolve_profile_with_config_dir(None, &nested_dir, ".taxo", Some(&user_config))
                .expect("Stufe 2 sollte klappen");
        assert!(matches!(
            level2,
            ResolvedProfile::Loaded {
                ref profile,
                source: ProfileSource::Directory(_),
            } if profile.name == "Sammlung"
        ));

        // Stufe 1: Explizites --profile schlägt Stufe 2
        let level1 = resolve_profile_with_config_dir(
            Some(&explicit_file),
            &nested_dir,
            ".taxo",
            Some(&user_config),
        )
        .expect("Stufe 1 sollte klappen");
        assert!(matches!(
            level1,
            ResolvedProfile::Loaded {
                ref profile,
                source: ProfileSource::Explicit(_),
            } if profile.name == "Explizit"
        ));
    }

    #[test]
    fn errors_when_explicit_profile_does_not_exist() {
        let missing = Path::new("nicht_vorhanden.profile.toml");
        let err = resolve_profile_with_config_dir(Some(missing), Path::new("."), ".taxo", None)
            .expect_err("Fehlendes explizites Profil muss fehlschlagen");
        assert!(matches!(err, ProfileError::NotFound(_)));
    }

    #[test]
    fn loads_screen_and_kosmos_profiles_from_repository() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));

        let screen = Profile::from_file(&manifest_dir.join("profiles/screen.profile.toml"))
            .expect("screen.profile.toml muss gültig sein");
        assert_eq!(screen.name, "screen");
        assert_eq!(screen.file_extension, ".taxo");
        assert!(screen.frontmatter.required_field_names().contains(&"kind"));
        assert!(screen.frontmatter.required_field_names().contains(&"lang"));
        assert!(screen.allowed_relations.contains(&"Naechste".to_string()));
        assert!(screen.allowed_relations.contains(&"Vertieft".to_string()));

        let kosmos = Profile::from_file(&manifest_dir.join("profiles/kosmos.profile.toml"))
            .expect("kosmos.profile.toml muss gültig sein");
        assert_eq!(kosmos.name, "kosmos");
        assert_eq!(kosmos.file_extension, ".taxo");
        assert!(
            kosmos
                .frontmatter
                .required_field_names()
                .contains(&"status")
        );
        assert_eq!(
            kosmos
                .frontmatter
                .fields
                .get("status")
                .map(|f| f.values.clone()),
            Some(vec![
                "aktiv".to_string(),
                "prototyp".to_string(),
                "idee".to_string(),
                "archiviert".to_string(),
            ])
        );
        assert!(kosmos.allowed_relations.contains(&"BautAuf".to_string()));
        assert!(kosmos.allowed_relations.contains(&"Begleitet".to_string()));
    }

    #[test]
    fn all_builtin_profiles_are_findable_and_valid_toml() {
        let profiles = builtin_profiles();
        assert_eq!(profiles.len(), 4);

        for entry in profiles {
            assert_eq!(
                find_builtin_profile(&entry.key.to_uppercase()),
                Some(entry),
                "Suche nach '{}' sollte case-insensitive funktionieren",
                entry.key
            );
            let parsed = Profile::from_toml_str(entry.toml, entry.key).unwrap_or_else(|err| {
                panic!("Builtin '{}' muss gültiges TOML sein: {err}", entry.key)
            });
            assert!(!parsed.name.is_empty());
        }

        assert!(find_builtin_profile("unbekannt").is_none());
    }
}

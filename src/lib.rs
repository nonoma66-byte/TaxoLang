//! Kernbibliothek für TaxoLang.
//!
//! Dieser Kern kennt ausschließlich die allgemeine TaxoLang-Syntax
//! (Frontmatter, Abschnitte, Blöcke, Sigils, Medienzuordnung) und enthält
//! bewusst keinerlei Fachlogik (z. B. Biologie oder Warenkunde).

pub mod frontmatter;

use std::fmt;

use serde::Serialize;

use crate::frontmatter::Metadata;

/// Fehler beim Einlesen und Parsen eines TaxoLang-Dokuments.
#[derive(Debug)]
pub enum ParseError {
    /// Ein mit `---` begonnenes Frontmatter wurde nicht mit `---` geschlossen.
    UnclosedFrontmatter,
    /// Das Frontmatter enthält gültiges YAML, aber keine Schlüssel-Wert-Map.
    FrontmatterNotAMapping,
    /// Das YAML-Frontmatter enthält einen Syntax- oder Typfehler.
    InvalidYaml(serde_yaml::Error),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnclosedFrontmatter => {
                write!(
                    f,
                    "YAML-Frontmatter beginnt mit '---', wird aber nicht geschlossen"
                )
            }
            Self::FrontmatterNotAMapping => {
                write!(
                    f,
                    "YAML-Frontmatter muss eine Schlüssel-Wert-Zuordnung (Map) sein"
                )
            }
            Self::InvalidYaml(err) => write!(f, "Ungültiges YAML im Frontmatter: {err}"),
        }
    }
}

impl std::error::Error for ParseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidYaml(err) => Some(err),
            Self::UnclosedFrontmatter | Self::FrontmatterNotAMapping => None,
        }
    }
}

impl From<serde_yaml::Error> for ParseError {
    fn from(err: serde_yaml::Error) -> Self {
        Self::InvalidYaml(err)
    }
}

/// Generische Repräsentation eines eingelesenen TaxoLang-Dokuments.
///
/// Wird in T1.3 um geparste Abschnitte (`sections`) und Syntax-Knoten erweitert.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GenericDocument {
    /// Generische Metadaten aus dem YAML-Frontmatter (leer, falls kein Header vorhanden).
    pub meta: Metadata,
    /// Roher Fließtext nach dem Frontmatter (wird in T1.3 strukturiert geparst).
    pub body: String,
}

/// Parst einen TaxoLang-Text in ein [`GenericDocument`].
pub fn parse_document(input: &str) -> Result<GenericDocument, ParseError> {
    let (meta, body) = frontmatter::extract_frontmatter(input)?;

    Ok(GenericDocument {
        meta,
        body: body.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn parses_quercus_robur_example_frontmatter() {
        let input = include_str!("../examples/Quercus_robur.taxo");
        let doc = parse_document(input).expect("Quercus_robur.taxo sollte parsebar sein");

        assert_eq!(doc.meta.get("rank"), Some(&json!("species")));
        assert_eq!(doc.meta.get("genus"), Some(&json!("Quercus")));
        assert_eq!(doc.meta.get("epithet"), Some(&json!("robur")));
        assert_eq!(doc.meta.get("year"), Some(&json!(1753)));
        assert_eq!(doc.meta["status"]["rl_de"], json!("*"));
        assert_eq!(doc.meta["ids"]["gbif"], json!(2878688));
        assert_eq!(doc.meta["media"]["blossom.1"]["license"], json!("CC0"));

        assert!(doc.body.contains("== Beschreibung =="));
        assert!(!doc.body.trim_start().starts_with("---"));

        // Sicherstellen, dass das komplette GenericDocument sauber nach JSON serialisiert.
        let json = serde_json::to_string(&doc).expect("JSON-Serialisierung sollte funktionieren");
        assert!(json.contains("\"Quercus\""));
    }

    #[test]
    fn parses_haemanthus_albiflos_example_frontmatter() {
        let input = include_str!("../examples/Haemanthus_albiflos.taxo");
        let doc = parse_document(input).expect("Haemanthus_albiflos.taxo sollte parsebar sein");

        assert_eq!(doc.meta.get("genus"), Some(&json!("Haemanthus")));
        assert_eq!(doc.meta.get("epithet"), Some(&json!("albiflos")));
        assert_eq!(doc.meta["ids"]["ipni"], json!("64682-1"));
        assert_eq!(
            doc.meta["media"]["default"]["author"],
            json!("Max Mustermann")
        );
        assert!(doc.body.contains("== Kultur & Pflege =="));
    }

    #[test]
    fn parses_warenkunde_examples_generically() {
        let garam = parse_document(include_str!("../examples/Garam_Masala.taxo"))
            .expect("Garam_Masala.taxo sollte parsebar sein");
        assert_eq!(garam.meta.get("kind"), Some(&json!("blend")));
        assert_eq!(garam.meta["parents"].as_array().map(Vec::len), Some(9));
        assert_eq!(
            garam.meta["nutrition_per_100g"]["calories"],
            json!("379 kcal")
        );

        let oil = parse_document(include_str!("../examples/Olivenoel_nativ_extra.taxo"))
            .expect("Olivenoel_nativ_extra.taxo sollte parsebar sein");
        assert_eq!(oil.meta.get("kind"), Some(&json!("oil")));
        assert_eq!(oil.meta.get("botanical"), Some(&json!("Olea europaea")));
        assert_eq!(oil.meta.get("origin"), Some(&json!("Mittelmeerraum")));
    }
}

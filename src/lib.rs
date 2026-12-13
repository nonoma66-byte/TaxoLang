//! Kernbibliothek für TaxoLang.
//!
//! Dieser Kern kennt ausschließlich die allgemeine TaxoLang-Syntax
//! (Frontmatter, Abschnitte, Blöcke, Sigils, Medienzuordnung) und enthält
//! bewusst keinerlei Fachlogik (z. B. Biologie oder Warenkunde).

pub mod ast;
pub mod check;
pub mod export;
pub mod frontmatter;
pub mod list;
pub mod media;
pub mod parser;
pub mod profile;
pub mod scanner;
pub mod tree;

use std::fmt;

use serde::Serialize;

use crate::ast::{InlineNode, Section};
use crate::frontmatter::Metadata;
use crate::media::MediaItem;

/// Fehler beim Einlesen und Parsen eines TaxoLang-Dokuments.
#[derive(Debug)]
pub enum ParseError {
    /// Ein mit `---` begonnenes Frontmatter wurde nicht mit `---` geschlossen.
    UnclosedFrontmatter,
    /// Das Frontmatter enthält gültiges YAML, aber keine Schlüssel-Wert-Map.
    FrontmatterNotAMapping,
    /// Das YAML-Frontmatter enthält einen Syntax- oder Typfehler.
    InvalidYaml(serde_yaml::Error),
    /// Ein mit `[-` begonnener Blockkommentar wurde nicht mit `-]` geschlossen.
    UnclosedBlockComment,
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
            Self::UnclosedBlockComment => {
                write!(
                    f,
                    "Blockkommentar beginnt mit '[-', wird aber nicht mit '-]' geschlossen"
                )
            }
        }
    }
}

impl std::error::Error for ParseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidYaml(err) => Some(err),
            Self::UnclosedFrontmatter
            | Self::FrontmatterNotAMapping
            | Self::UnclosedBlockComment => None,
        }
    }
}

impl From<serde_yaml::Error> for ParseError {
    fn from(err: serde_yaml::Error) -> Self {
        Self::InvalidYaml(err)
    }
}

/// Generische Repräsentation eines vollständig geparsten TaxoLang-Dokuments.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GenericDocument {
    /// Generische Metadaten aus dem YAML-Frontmatter (leer, falls kein Header vorhanden).
    pub meta: Metadata,
    /// Strukturierte Abschnitte (`== Titel ==`) mit ihren Absätzen, Notizen und Sigils.
    pub sections: Vec<Section>,
    /// Zugeordnete Medien im selben Ordner inkl. aufgelöster Metadaten.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<MediaItem>,
}

impl GenericDocument {
    /// Liefert alle Inline-Knoten (Fließtext und Sigils) über sämtliche Abschnitte hinweg.
    pub fn all_nodes(&self) -> impl Iterator<Item = &InlineNode> {
        self.sections
            .iter()
            .flat_map(|section| &section.blocks)
            .flat_map(|block| block.nodes())
    }
}

/// Parst einen TaxoLang-Text in ein [`GenericDocument`].
pub fn parse_document(input: &str) -> Result<GenericDocument, ParseError> {
    let (meta, body) = frontmatter::extract_frontmatter(input)?;
    let sections = parser::parse_body(body)?;

    Ok(GenericDocument {
        meta,
        sections,
        media: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::ast::Block;

    use super::*;

    #[test]
    fn parses_quercus_robur_example_completely() {
        let input = include_str!("../examples/Quercus_robur.taxo");
        let doc = parse_document(input).expect("Quercus_robur.taxo sollte parsebar sein");

        // Frontmatter prüfen
        assert_eq!(doc.meta.get("rank"), Some(&json!("species")));
        assert_eq!(doc.meta.get("genus"), Some(&json!("Quercus")));
        assert_eq!(doc.meta.get("epithet"), Some(&json!("robur")));
        assert_eq!(doc.meta.get("year"), Some(&json!(1753)));
        assert_eq!(doc.meta["status"]["rl_de"], json!("*"));
        assert_eq!(doc.meta["ids"]["gbif"], json!(2878688));
        assert_eq!(doc.meta["media"]["blossom.1"]["license"], json!("CC0"));

        // Abschnitte prüfen (Kommentare am Anfang dürfen keinen leeren Abschnitt erzeugen)
        let titles: Vec<Option<&str>> = doc.sections.iter().map(|s| s.title.as_deref()).collect();
        assert_eq!(
            titles,
            vec![
                Some("Beschreibung"),
                Some("Standort & Ökologie"),
                Some("Bestimmung & Verwechslung"),
            ]
        );

        // Sigils quer über das Dokument prüfen
        let nodes: Vec<&InlineNode> = doc.all_nodes().collect();
        assert!(nodes.contains(&&InlineNode::EntityRef {
            label: "Stieleiche".to_string(),
            target: Some("Quercus robur".to_string()),
        }));
        assert!(nodes.contains(&&InlineNode::Alias {
            label: "Deutsche Eiche".to_string(),
            kind: Some("de".to_string()),
        }));
        assert!(nodes.contains(&&InlineNode::Alias {
            label: "Quercus pedunculata".to_string(),
            kind: Some("syn".to_string()),
        }));
        assert!(nodes.contains(&&InlineNode::Attribute {
            key: "Wuchshöhe".to_string(),
            value: Some("20-40".to_string()),
            unit: Some("m".to_string()),
        }));
        assert!(nodes.contains(&&InlineNode::Attribute {
            key: "winterhart".to_string(),
            value: None,
            unit: None,
        }));
        assert!(nodes.contains(&&InlineNode::Relation {
            relation_type: "Mykorrhiza".to_string(),
            target: Some("Boletus edulis".to_string()),
        }));
        assert!(nodes.contains(&&InlineNode::Relation {
            relation_type: "Verwechslung".to_string(),
            target: Some("Quercus petraea".to_string()),
        }));

        // Notiz-Block im letzten Abschnitt prüfen
        let last_section = doc.sections.last().expect("Letzter Abschnitt existiert");
        assert!(matches!(
            last_section.blocks.last(),
            Some(Block::Note { .. })
        ));

        // JSON-Serialisierung und Abwesenheit von Kommentaren prüfen
        let json = serde_json::to_string(&doc).expect("JSON-Serialisierung sollte funktionieren");
        assert!(!json.contains("Referenzdatensatz"));
        assert!(!json.contains("Redaktionsnotizen"));
    }

    #[test]
    fn parses_haemanthus_albiflos_example_completely() {
        let input = include_str!("../examples/Haemanthus_albiflos.taxo");
        let doc = parse_document(input).expect("Haemanthus_albiflos.taxo sollte parsebar sein");

        assert_eq!(doc.meta.get("genus"), Some(&json!("Haemanthus")));
        assert_eq!(doc.meta.get("epithet"), Some(&json!("albiflos")));
        assert_eq!(doc.meta["ids"]["ipni"], json!("64682-1"));
        assert_eq!(
            doc.meta["media"]["default"]["author"],
            json!("Max Mustermann")
        );

        let titles: Vec<Option<&str>> = doc.sections.iter().map(|s| s.title.as_deref()).collect();
        assert_eq!(
            titles,
            vec![
                Some("Beschreibung"),
                Some("Kultur & Pflege"),
                Some("Verwechslung"),
            ]
        );

        let nodes: Vec<&InlineNode> = doc.all_nodes().collect();
        assert!(nodes.contains(&&InlineNode::EntityRef {
            label: "Weißblütige Blutblume".to_string(),
            target: Some("Haemanthus albiflos".to_string()),
        }));
        assert!(nodes.contains(&&InlineNode::Attribute {
            key: "Temperatur".to_string(),
            value: Some("10-22".to_string()),
            unit: Some("°C".to_string()),
        }));
        assert!(nodes.contains(&&InlineNode::Attribute {
            key: "immergrün".to_string(),
            value: None,
            unit: None,
        }));
        assert!(nodes.contains(&&InlineNode::Attribute {
            key: "giftig".to_string(),
            value: None,
            unit: None,
        }));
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

        let garam_nodes: Vec<&InlineNode> = garam.all_nodes().collect();
        assert!(garam_nodes.contains(&&InlineNode::Alias {
            label: "Garam Masala".to_string(),
            kind: Some("de".to_string()),
        }));
        assert!(garam_nodes.contains(&&InlineNode::Attribute {
            key: "Dosierung".to_string(),
            value: Some("0.5-1".to_string()),
            unit: Some("TL pro Gericht".to_string()),
        }));
        assert!(garam_nodes.contains(&&InlineNode::Attribute {
            key: "Rezept".to_string(),
            value: Some("./Grundrezepte/Garam Masala.cook".to_string()),
            unit: None,
        }));
        let constituent_count = garam_nodes
            .iter()
            .filter(|n| {
                matches!(
                    n,
                    InlineNode::Relation { relation_type, .. } if relation_type == "Bestandteil"
                )
            })
            .count();
        assert_eq!(constituent_count, 9);

        let oil = parse_document(include_str!("../examples/Olivenoel_nativ_extra.taxo"))
            .expect("Olivenoel_nativ_extra.taxo sollte parsebar sein");
        assert_eq!(oil.meta.get("kind"), Some(&json!("oil")));
        assert_eq!(oil.meta.get("botanical"), Some(&json!("Olea europaea")));
        assert_eq!(oil.meta.get("origin"), Some(&json!("Mittelmeerraum")));

        let oil_nodes: Vec<&InlineNode> = oil.all_nodes().collect();
        assert!(oil_nodes.contains(&&InlineNode::Alias {
            label: "Olivenöl nativ extra".to_string(),
            kind: Some("de".to_string()),
        }));
        assert!(oil_nodes.contains(&&InlineNode::Attribute {
            key: "Rauchpunkt".to_string(),
            value: Some("160-190".to_string()),
            unit: Some("°C".to_string()),
        }));
    }
}

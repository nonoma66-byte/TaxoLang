//! Generischer Syntaxbaum (AST) für TaxoLang-Dokumente.
//!
//! Alle Typen sind bewusst fachneutral gehalten (keine Biologie- oder
//! Warenkunde-Begriffe im Kern).

use serde::Serialize;

/// Ein benannter (oder einleitender) Abschnitt im Dokument.
///
/// Abschnitte werden im Text durch `== Abschnittsname ==` eingeleitet.
/// Text vor dem ersten Abschnitt erhält `title: None`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Section {
    /// Name des Abschnitts (`None`, falls Inhalt vor dem ersten `== ... ==` steht).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Absätze und Notizen innerhalb dieses Abschnitts.
    pub blocks: Vec<Block>,
}

/// Struktureller Block innerhalb eines Abschnitts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    /// Normaler Textabsatz aus einer oder mehreren aufeinanderfolgenden Zeilen.
    Paragraph {
        /// Geparste Inline-Elemente (Text und Sigils) in Dokumentreihenfolge.
        nodes: Vec<InlineNode>,
    },
    /// Hervorgehobene Notiz (`> Text`), die als strukturiertes Element erhalten bleibt.
    Note {
        /// Geparste Inline-Elemente innerhalb der Notiz.
        nodes: Vec<InlineNode>,
    },
}

impl Block {
    /// Liefert die Inline-Knoten dieses Blocks unabhängig vom Block-Typ.
    pub fn nodes(&self) -> &[InlineNode] {
        match self {
            Self::Paragraph { nodes } | Self::Note { nodes } => nodes,
        }
    }
}

/// Inline-Knoten innerhalb eines Absatzes oder einer Notiz.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InlineNode {
    /// Normaler Fließtext (inkl. Markdown-Formatierung wie `**fett**` / `*kursiv*`).
    Text { text: String },
    /// `@Label{ziel_id}` oder `@Wort` – Verweis auf ein Objekt/Taxon.
    EntityRef {
        label: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        target: Option<String>,
    },
    /// `~Label{typ}` oder `~Wort` – Alias, Synonym oder Trivialname.
    Alias {
        label: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
    },
    /// `#Key{wert%einheit}`, `#Key{wert}` oder `#Tag` – Merkmal, Eigenschaft oder Tag.
    Attribute {
        key: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        value: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
    },
    /// `&Typ{ziel_id}` (oder tolerant `&Typ`) – Gerichtete Beziehung.
    Relation {
        relation_type: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        target: Option<String>,
    },
}

//! Generischer Parser und Exporter für die Nebenformate `.taxo.list` (Listen)
//! und `.taxo.inv` (Bestände & Inventare).
//!
//! Beide Formate teilen sich dieselbe profilneutrale Zeilen-Grammatik:
//! `- [optional: [ ]/[x]] [optional: [ID]] [optional: <Zahl>x] <Text & Sigils>`
//! sowie optional eingerückte Folgezeilen (`> Notiz` oder weitere Sigils/Text).

use std::fmt;
use std::path::Path;

use serde::Serialize;

use crate::ParseError;
use crate::ast::InlineNode;
use crate::frontmatter::{Metadata, extract_frontmatter};
use crate::parser::{
    parse_inline, parse_section_heading, strip_block_comments, strip_line_comment,
};

/// Art eines Nebenformat-Dokuments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ListKind {
    /// Kuratierte Liste, Checkliste, Exkursion oder Ablauf (`.taxo.list`).
    List,
    /// Konkreter Bestand / Inventar mit optionalen IDs & Mengen (`.taxo.inv`).
    Inventory,
}

impl ListKind {
    /// Erkennt `.taxo.list` und `.taxo.inv` case-insensitive anhand des Dateinamens.
    pub fn from_path(path: &Path) -> Option<Self> {
        Self::from_path_with_base_extension(path, ".taxo")
    }

    /// Erkennt `<base_ext>.list` und `<base_ext>.inv` case-insensitive (z. B. `.geo.list`).
    pub fn from_path_with_base_extension(path: &Path, base_ext: &str) -> Option<Self> {
        let file_name = path.file_name()?.to_str()?;
        let normalized_base = if base_ext.starts_with('.') {
            base_ext.to_ascii_lowercase()
        } else {
            format!(".{}", base_ext.to_ascii_lowercase())
        };
        let lower = file_name.to_ascii_lowercase();

        if lower.ends_with(&format!("{normalized_base}.list")) {
            Some(Self::List)
        } else if lower.ends_with(&format!("{normalized_base}.inv")) {
            Some(Self::Inventory)
        } else {
            None
        }
    }
}

/// Optionale Stückzahl aus einem Mengen-Präfix wie `2x`, `0x`, `1.5x` oder `1,5x`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Quantity {
    /// Ganzzahlige Stückzahl (wird im JSON als Ganzzahl serialisiert, z. B. `2`).
    Int(u64),
    /// Dezimale Menge (wird im JSON als Gleitkommazahl serialisiert, z. B. `1.5`).
    Float(f64),
}

impl fmt::Display for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(n) => write!(f, "{n}"),
            Self::Float(n) => write!(f, "{n}"),
        }
    }
}

/// Einzelner Listen- oder Inventarposten (`- ...`) inkl. optional eingerückter Notizen.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListItem {
    /// Optionale Checkbox (`Some(true)` bei `[x]`/`[X]`, `Some(false)` bei `[ ]`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
    /// Optionale Inventar- oder Posten-ID aus `[ID]` (z. B. `"INV-001"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Optionale Stückzahl aus `<Zahl>x` (z. B. `2x` → `2`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantity: Option<Quantity>,
    /// Geparster Inline-Inhalt (Text und Sigils `@`, `~`, `#`, `&`).
    pub nodes: Vec<InlineNode>,
    /// Eingerückte Notizen (`  > ...`), die direkt zu diesem Posten gehören.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Vec<InlineNode>>,
}

impl ListItem {
    /// Liefert alle Inline-Knoten dieses Postens (Hauptinhalt sowie eingerückte Notizen).
    pub fn all_nodes(&self) -> impl Iterator<Item = &InlineNode> {
        self.nodes
            .iter()
            .chain(self.notes.iter().flat_map(|n| n.iter()))
    }
}

/// Ein benannter oder anonymer Abschnitt (`== Titel ==`) innerhalb einer Liste/Inventars.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListSection {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub items: Vec<ListItem>,
    /// Freie, nicht-eingerückte Abschnittsnotizen (`> ...`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Vec<InlineNode>>,
}

/// Vollständig geparstes `.taxo.list`- oder `.taxo.inv`-Dokument.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListDocument {
    pub kind: ListKind,
    pub meta: Metadata,
    pub sections: Vec<ListSection>,
}

impl ListDocument {
    /// Liefert alle Inline-Knoten über sämtliche Abschnitte, Posten und Notizen hinweg.
    pub fn all_nodes(&self) -> impl Iterator<Item = &InlineNode> {
        self.sections.iter().flat_map(|section| {
            section
                .items
                .iter()
                .flat_map(ListItem::all_nodes)
                .chain(section.notes.iter().flat_map(|note| note.iter()))
        })
    }

    /// Iteriert über alle Posten zusammen mit ihrem optionalen Abschnittstitel.
    pub fn all_items(&self) -> impl Iterator<Item = (Option<&str>, &ListItem)> {
        self.sections.iter().flat_map(|section| {
            let title = section.title.as_deref();
            section.items.iter().map(move |item| (title, item))
        })
    }
}

/// Parst eine `.taxo.list`- oder `.taxo.inv`-Datei vollständig in ein [`ListDocument`].
pub fn parse_list_document(input: &str, kind: ListKind) -> Result<ListDocument, ParseError> {
    let (meta, body) = extract_frontmatter(input)?;
    let sections = parse_list_body(body)?;

    Ok(ListDocument {
        kind,
        meta,
        sections,
    })
}

/// Parst den Körper eines Listen-/Inventar-Dokuments nach dem YAML-Frontmatter.
pub fn parse_list_body(body: &str) -> Result<Vec<ListSection>, ParseError> {
    let without_block_comments = strip_block_comments(body)?;

    let mut sections: Vec<ListSection> = Vec::new();
    let mut current_title: Option<String> = None;
    let mut current_items: Vec<ListItem> = Vec::new();
    let mut current_notes: Vec<Vec<InlineNode>> = Vec::new();
    let mut active_item: Option<ListItem> = None;

    for raw_line in without_block_comments.lines() {
        let line = strip_line_comment(raw_line);
        let trimmed = line.trim();

        if trimmed.is_empty() {
            flush_item(&mut active_item, &mut current_items);
            continue;
        }

        if let Some(heading) = parse_section_heading(trimmed) {
            flush_item(&mut active_item, &mut current_items);
            push_section_if_non_empty(
                &mut sections,
                current_title.take(),
                &mut current_items,
                &mut current_notes,
            );
            current_title = Some(heading.to_string());
            continue;
        }

        // Eingerückte Folgezeile (mindestens 2 Leerzeichen oder Tab) gehört zum aktiven Posten.
        let is_indented = line.starts_with("  ") || line.starts_with('\t');
        if is_indented && let Some(item) = active_item.as_mut() {
            if let Some(note_rest) = trimmed.strip_prefix('>') {
                let note_text = note_rest.trim();
                if !note_text.is_empty() {
                    item.notes.push(parse_inline(note_text));
                }
            } else {
                append_inline_continuation(&mut item.nodes, trimmed);
            }
            continue;
        }

        // Neue Posten-Zeile (`- ...`)
        if let Some(item_rest) = strip_list_bullet(trimmed) {
            flush_item(&mut active_item, &mut current_items);
            active_item = Some(parse_list_item_line(item_rest));
            continue;
        }

        // Freie, nicht-eingerückte Abschnittsnotiz (`> ...`)
        if let Some(note_rest) = trimmed.strip_prefix('>') {
            flush_item(&mut active_item, &mut current_items);
            let note_text = note_rest.trim();
            if !note_text.is_empty() {
                current_notes.push(parse_inline(note_text));
            }
            continue;
        }

        // Fallback für sonstige freie Zeilen (z. B. Einleitungshinweis ohne `- `): als Notiz erhalten.
        flush_item(&mut active_item, &mut current_items);
        current_notes.push(parse_inline(trimmed));
    }

    flush_item(&mut active_item, &mut current_items);
    push_section_if_non_empty(
        &mut sections,
        current_title,
        &mut current_items,
        &mut current_notes,
    );

    Ok(sections)
}

/// Exportiert ein [`ListDocument`] als CSV-Tabelle (eine Zeile pro Posten).
pub fn list_to_csv(doc: &ListDocument) -> String {
    list_to_delimited(doc, ',')
}

/// Exportiert ein [`ListDocument`] als TSV-Tabelle (eine Zeile pro Posten).
pub fn list_to_tsv(doc: &ListDocument) -> String {
    list_to_delimited(doc, '\t')
}

/// Exportiert ein [`ListDocument`] als sauber lesbares Markdown.
pub fn list_to_markdown(doc: &ListDocument) -> String {
    let mut lines = Vec::new();

    if let Some(title) = doc.meta.get("title").and_then(|v| v.as_str()) {
        lines.push(format!("# {title}"));
        lines.push(String::new());
    }

    for section in &doc.sections {
        if let Some(title) = &section.title {
            lines.push(format!("## {title}"));
            lines.push(String::new());
        }

        for item in &section.items {
            let mut prefix = String::from("- ");
            if let Some(checked) = item.checked {
                prefix.push_str(if checked { "[x] " } else { "[ ] " });
            }
            if let Some(id) = &item.id {
                prefix.push_str(&format!("**[{id}]** "));
            }
            if let Some(qty) = &item.quantity {
                prefix.push_str(&format!("{qty}x "));
            }
            let body = render_nodes_plain(&item.nodes);
            lines.push(format!("{prefix}{body}"));

            for note in &item.notes {
                lines.push(format!("  > {}", render_nodes_plain(note)));
            }
        }

        if !section.items.is_empty() && !section.notes.is_empty() {
            lines.push(String::new());
        }

        for note in &section.notes {
            lines.push(format!("> {}", render_nodes_plain(note)));
        }

        lines.push(String::new());
    }

    lines.join("\n").trim_end().to_string()
}

fn list_to_delimited(doc: &ListDocument, delimiter: char) -> String {
    let sep = delimiter.to_string();
    let mut rows = vec![
        [
            "section",
            "id",
            "checked",
            "quantity",
            "text",
            "entities",
            "attributes",
            "notes",
        ]
        .join(&sep),
    ];

    for (section, item) in doc.all_items() {
        let checked_str = match item.checked {
            Some(true) => "true",
            Some(false) => "false",
            None => "",
        };
        let qty_str = item
            .quantity
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default();
        let text = render_nodes_plain(&item.nodes);

        let entities = item
            .all_nodes()
            .filter_map(|node| match node {
                InlineNode::EntityRef { label, target } => Some(target.as_deref().unwrap_or(label)),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("; ");

        let attributes = item
            .all_nodes()
            .filter_map(|node| match node {
                InlineNode::Attribute { key, value, unit } => match (value, unit) {
                    (Some(v), Some(u)) => Some(format!("{key}={v} {u}")),
                    (Some(v), None) => Some(format!("{key}={v}")),
                    (None, _) => Some(key.clone()),
                },
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("; ");

        let notes = item
            .notes
            .iter()
            .map(|n| render_nodes_plain(n))
            .collect::<Vec<_>>()
            .join(" | ");

        let cells = [
            section.unwrap_or(""),
            item.id.as_deref().unwrap_or(""),
            checked_str,
            &qty_str,
            &text,
            &entities,
            &attributes,
            &notes,
        ];
        let escaped: Vec<String> = cells
            .iter()
            .map(|cell| escape_delimited(cell, delimiter))
            .collect();
        rows.push(escaped.join(&sep));
    }

    rows.join("\n")
}

fn escape_delimited(field: &str, delimiter: char) -> String {
    if field.contains(delimiter) || field.contains('"') || field.contains('\n') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

fn render_nodes_plain(nodes: &[InlineNode]) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            InlineNode::Text { text } => out.push_str(text),
            InlineNode::EntityRef { label, .. } => out.push_str(label),
            InlineNode::Alias { label, .. } => out.push_str(label),
            InlineNode::Attribute { key, value, unit } => match (value, unit) {
                (Some(v), Some(u)) => out.push_str(&format!("{key}: {v} {u}")),
                (Some(v), None) => out.push_str(&format!("{key}: {v}")),
                (None, _) => out.push_str(&format!("#{key}")),
            },
            InlineNode::Relation {
                relation_type,
                target,
            } => match target {
                Some(t) => out.push_str(&format!("{relation_type} ({t})")),
                None => out.push_str(relation_type),
            },
        }
    }
    out.trim().to_string()
}

fn strip_list_bullet(trimmed: &str) -> Option<&str> {
    let rest = trimmed.strip_prefix('-')?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest.trim_start())
    } else {
        None
    }
}

/// Zerlegt den Inhalt nach `- ` in optionale Präfixe (`[ ]`/`[x]`, `[ID]`, `<Zahl>x`)
/// und den anschließenden Inline-Text inkl. Sigils.
fn parse_list_item_line(input: &str) -> ListItem {
    let mut rest = input.trim_start();
    let mut checked: Option<bool> = None;
    let mut id: Option<String> = None;
    let mut quantity: Option<Quantity> = None;

    loop {
        if checked.is_none()
            && let Some((state, after)) = parse_checkbox_prefix(rest)
        {
            checked = Some(state);
            rest = after;
            continue;
        }

        if id.is_none()
            && let Some((parsed_id, after)) = parse_id_prefix(rest)
        {
            id = Some(parsed_id.to_string());
            rest = after;
            continue;
        }

        if quantity.is_none()
            && let Some((parsed_qty, after)) = parse_quantity_prefix(rest)
        {
            quantity = Some(parsed_qty);
            rest = after;
            continue;
        }

        break;
    }

    ListItem {
        checked,
        id,
        quantity,
        nodes: parse_inline(rest),
        notes: Vec::new(),
    }
}

fn parse_checkbox_prefix(input: &str) -> Option<(bool, &str)> {
    let (state, after) = if let Some(rest) = input.strip_prefix("[ ]") {
        (false, rest)
    } else {
        let rest = input
            .strip_prefix("[x]")
            .or_else(|| input.strip_prefix("[X]"))?;
        (true, rest)
    };

    if after.is_empty() || after.starts_with(char::is_whitespace) {
        Some((state, after.trim_start()))
    } else {
        None
    }
}

fn parse_id_prefix(input: &str) -> Option<(&str, &str)> {
    let after_open = input.strip_prefix('[')?;
    let close_pos = after_open.find(']')?;
    let inner = &after_open[..close_pos];
    let after_close = &after_open[close_pos + 1..];

    if inner.is_empty() || inner.chars().any(char::is_whitespace) || inner.eq_ignore_ascii_case("x")
    {
        return None;
    }

    if after_close.is_empty() || after_close.starts_with(char::is_whitespace) {
        Some((inner, after_close.trim_start()))
    } else {
        None
    }
}

fn parse_quantity_prefix(input: &str) -> Option<(Quantity, &str)> {
    let token_end = input.find(char::is_whitespace).unwrap_or(input.len());
    let token = &input[..token_end];
    let num_part = token
        .strip_suffix('x')
        .or_else(|| token.strip_suffix('X'))?;

    if num_part.is_empty() || !num_part.chars().next()?.is_ascii_digit() {
        return None;
    }

    let normalized_num = num_part.replace(',', ".");
    let quantity = if let Ok(int_val) = normalized_num.parse::<u64>() {
        Quantity::Int(int_val)
    } else if let Ok(float_val) = normalized_num.parse::<f64>()
        && float_val.is_finite()
        && float_val >= 0.0
    {
        Quantity::Float(float_val)
    } else {
        return None;
    };

    Some((quantity, input[token_end..].trim_start()))
}

fn append_inline_continuation(nodes: &mut Vec<InlineNode>, trimmed_line: &str) {
    let mut extra = parse_inline(trimmed_line);
    if extra.is_empty() {
        return;
    }

    if !nodes.is_empty() {
        match nodes.last_mut() {
            Some(InlineNode::Text { text }) => {
                if !text.ends_with(char::is_whitespace) {
                    text.push(' ');
                }
            }
            _ => {
                nodes.push(InlineNode::Text {
                    text: " ".to_string(),
                });
            }
        }
    }

    // Falls der neue Block ebenfalls mit Text beginnt, sauber mit dem vorangehenden Text verschmelzen.
    if let (Some(InlineNode::Text { text: prev }), Some(InlineNode::Text { text: next })) =
        (nodes.last_mut(), extra.first())
    {
        prev.push_str(next);
        nodes.extend(extra.drain(1..));
    } else {
        nodes.extend(extra);
    }
}

fn flush_item(active_item: &mut Option<ListItem>, items: &mut Vec<ListItem>) {
    if let Some(item) = active_item.take() {
        items.push(item);
    }
}

fn push_section_if_non_empty(
    sections: &mut Vec<ListSection>,
    title: Option<String>,
    items: &mut Vec<ListItem>,
    notes: &mut Vec<Vec<InlineNode>>,
) {
    if title.is_some() || !items.is_empty() || !notes.is_empty() {
        sections.push(ListSection {
            title,
            items: std::mem::take(items),
            notes: std::mem::take(notes),
        });
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn detects_list_and_inventory_extensions_case_insensitively() {
        assert_eq!(
            ListKind::from_path(Path::new("exkursion.taxo.list")),
            Some(ListKind::List)
        );
        assert_eq!(
            ListKind::from_path(Path::new("REGAL.TAXO.INV")),
            Some(ListKind::Inventory)
        );
        assert_eq!(ListKind::from_path(Path::new("Quercus_robur.taxo")), None);
        assert_eq!(
            ListKind::from_path_with_base_extension(Path::new("funde.geo.inv"), ".geo"),
            Some(ListKind::Inventory)
        );
    }

    #[test]
    fn parses_list_with_checkboxes_quantities_multiline_notes_and_comments() {
        let input = "\
---
title: \"Frühjahrs-Exkursion Stadtwald\"
date: 2026-05-12
---

-- Kommentar wird ignoriert
== Beobachtungen ==
- [x] 3x @Stieleiche{Quercus robur} #Zustand{vital} -- Zeilenkommentar
  > Am Nordhang, alle drei blühend
  #Standort{Waldrand}
- [ ] @Quercus petraea #Status{noch suchen}

> Wetter: sonnig, 18 °C
";

        let doc = parse_list_document(input, ListKind::List).expect("Liste sollte parsebar sein");
        assert_eq!(doc.kind, ListKind::List);
        assert_eq!(doc.meta["title"], json!("Frühjahrs-Exkursion Stadtwald"));
        assert_eq!(doc.sections.len(), 1);

        let sec = &doc.sections[0];
        assert_eq!(sec.title.as_deref(), Some("Beobachtungen"));
        assert_eq!(sec.items.len(), 2);
        assert_eq!(sec.notes.len(), 1);

        let first = &sec.items[0];
        assert_eq!(first.checked, Some(true));
        assert_eq!(first.id, None);
        assert_eq!(first.quantity, Some(Quantity::Int(3)));
        assert_eq!(first.notes.len(), 1);
        assert!(first.nodes.contains(&InlineNode::EntityRef {
            label: "Stieleiche".to_string(),
            target: Some("Quercus robur".to_string()),
        }));
        assert!(first.nodes.contains(&InlineNode::Attribute {
            key: "Standort".to_string(),
            value: Some("Waldrand".to_string()),
            unit: None,
        }));

        let second = &sec.items[1];
        assert_eq!(second.checked, Some(false));
        assert_eq!(second.quantity, None);
    }

    #[test]
    fn parses_inventory_with_ids_checkboxes_decimal_quantities_and_exports() {
        let input = "\
---
title: \"Gewürzregal\"
---

== Gewürze ==
- [INV-001] @Garam Masala #Menge{45%g} #Ort{Regal oben}
- [x] [INV-002] 1,5x @Olivenoel nativ extra #Status{zurückgegeben}
  > Eine Flasche noch ungeöffnet
- [INV-003] [ ] 0x @Piper nigrum #Status{leer}
";

        let doc =
            parse_list_document(input, ListKind::Inventory).expect("Inventar sollte parsebar sein");
        let items = &doc.sections[0].items;
        assert_eq!(items.len(), 3);

        assert_eq!(items[0].id.as_deref(), Some("INV-001"));
        assert_eq!(items[0].checked, None);
        assert_eq!(items[0].quantity, None);

        assert_eq!(items[1].id.as_deref(), Some("INV-002"));
        assert_eq!(items[1].checked, Some(true));
        assert_eq!(items[1].quantity, Some(Quantity::Float(1.5)));
        assert_eq!(items[1].notes.len(), 1);

        // Auch [ID] vor [ ] wird tolerant erkannt.
        assert_eq!(items[2].id.as_deref(), Some("INV-003"));
        assert_eq!(items[2].checked, Some(false));
        assert_eq!(items[2].quantity, Some(Quantity::Int(0)));

        // JSON-Serialisierung prüfen (Ganzzahl als Int, Float als Float)
        let json_val = serde_json::to_value(&doc).expect("JSON-Export sollte funktionieren");
        assert_eq!(json_val["kind"], json!("inventory"));
        assert_eq!(json_val["sections"][0]["items"][1]["quantity"], json!(1.5));
        assert_eq!(json_val["sections"][0]["items"][2]["quantity"], json!(0));

        // CSV & Markdown Export prüfen
        let csv = list_to_csv(&doc);
        assert!(csv.contains("section,id,checked,quantity,text,entities,attributes,notes"));
        assert!(csv.contains("Gewürze,INV-001,,"));
        assert!(csv.contains("Gewürze,INV-002,true,1.5"));

        let md = list_to_markdown(&doc);
        assert!(md.contains("# Gewürzregal"));
        assert!(md.contains("- [x] **[INV-002]** 1.5x"));
        assert!(md.contains("  > Eine Flasche noch ungeöffnet"));
    }
}

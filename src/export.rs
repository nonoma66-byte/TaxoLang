//! Export-Formate (`csv`, `tsv`, `md`) und Grundgerüst-Generator (`taxo new`).

use serde_json::Value;

use crate::GenericDocument;
use crate::ast::{Block, InlineNode};

/// Exportiert alle extrahierten Sigil-Knoten eines Dokuments als RFC-4180-CSV.
pub fn to_csv(doc: &GenericDocument) -> String {
    render_delimited(doc, ',')
}

/// Exportiert alle extrahierten Sigil-Knoten eines Dokuments als TSV (Tab-getrennt).
pub fn to_tsv(doc: &GenericDocument) -> String {
    render_delimited(doc, '\t')
}

fn render_delimited(doc: &GenericDocument, delimiter: char) -> String {
    let mut lines = Vec::new();
    lines.push(format_row(
        &["section", "type", "key", "value", "unit_or_kind"],
        delimiter,
    ));

    for section in &doc.sections {
        let section_name = section.title.as_deref().unwrap_or("");
        for block in &section.blocks {
            for node in block.nodes() {
                match node {
                    InlineNode::Text { .. } => {}
                    InlineNode::EntityRef { label, target } => {
                        lines.push(format_row(
                            &[
                                section_name,
                                "entity_ref",
                                label,
                                target.as_deref().unwrap_or(""),
                                "",
                            ],
                            delimiter,
                        ));
                    }
                    InlineNode::Alias { label, kind } => {
                        lines.push(format_row(
                            &[
                                section_name,
                                "alias",
                                label,
                                "",
                                kind.as_deref().unwrap_or(""),
                            ],
                            delimiter,
                        ));
                    }
                    InlineNode::Attribute { key, value, unit } => {
                        lines.push(format_row(
                            &[
                                section_name,
                                "attribute",
                                key,
                                value.as_deref().unwrap_or(""),
                                unit.as_deref().unwrap_or(""),
                            ],
                            delimiter,
                        ));
                    }
                    InlineNode::Relation {
                        relation_type,
                        target,
                    } => {
                        lines.push(format_row(
                            &[
                                section_name,
                                "relation",
                                relation_type,
                                target.as_deref().unwrap_or(""),
                                "",
                            ],
                            delimiter,
                        ));
                    }
                }
            }
        }
    }

    lines.join("\n")
}

fn format_row(fields: &[&str], delimiter: char) -> String {
    fields
        .iter()
        .map(|field| escape_delimited_field(field, delimiter))
        .collect::<Vec<_>>()
        .join(&delimiter.to_string())
}

fn escape_delimited_field(field: &str, delimiter: char) -> String {
    if delimiter == '\t' {
        return field.replace(['\t', '\r', '\n'], " ");
    }

    let needs_quotes = field.contains(delimiter)
        || field.contains('"')
        || field.contains('\n')
        || field.contains('\r');

    if needs_quotes {
        let escaped = field.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        field.to_string()
    }
}

/// Exportiert ein [`GenericDocument`] als lesbares Markdown inkl. Kursiv-Typografie
/// für wissenschaftliche Namen (`genus`/`epithet`) und Synonyme (`{syn}`/`{bas}`).
pub fn to_markdown(doc: &GenericDocument, fallback_title: Option<&str>) -> String {
    let mut out = Vec::new();

    if let Some(heading) = build_markdown_title(doc, fallback_title) {
        out.push(format!("# {heading}"));
    }

    for section in &doc.sections {
        if let Some(title) = &section.title {
            if !out.is_empty() {
                out.push(String::new());
            }
            out.push(format!("## {title}"));
        }

        for block in &section.blocks {
            if !out.is_empty() {
                out.push(String::new());
            }
            match block {
                Block::Paragraph { nodes } => {
                    out.push(render_inline_markdown(nodes));
                }
                Block::Note { nodes } => {
                    out.push(format!("> {}", render_inline_markdown(nodes)));
                }
            }
        }
    }

    if !doc.media.is_empty() {
        if !out.is_empty() {
            out.push(String::new());
        }
        out.push("## Medien".to_string());
        out.push(String::new());

        for item in &doc.media {
            let alt = item.metadata.caption.as_deref().unwrap_or(&item.key);
            let mut attribution = Vec::new();
            if let Some(author) = &item.metadata.author {
                attribution.push(format!("Urheber: {author}"));
            }
            if let Some(license) = &item.metadata.license {
                attribution.push(format!("Lizenz: {license}"));
            }
            if let Some(date) = &item.metadata.date {
                attribution.push(format!("Datum: {date}"));
            }

            if attribution.is_empty() {
                out.push(format!("- ![{alt}]({})", item.file_name));
            } else {
                out.push(format!(
                    "- ![{alt}]({}) ({})",
                    item.file_name,
                    attribution.join(", ")
                ));
            }
        }
    }

    out.join("\n")
}

/// Baut den Markdown-Titel inkl. korrekter wissenschaftlicher Kursiv-Typografie,
/// falls entsprechende Frontmatter-Felder (`genus`, `epithet`, `infra_rank`, …) vorliegen.
fn build_markdown_title(doc: &GenericDocument, fallback_title: Option<&str>) -> Option<String> {
    let genus = meta_str(&doc.meta, "genus");
    let epithet = meta_str(&doc.meta, "epithet");
    let infra_rank = meta_str(&doc.meta, "infra_rank");
    let infra_epithet = meta_str(&doc.meta, "infra_epithet");
    let cultivar = meta_str(&doc.meta, "cultivar");
    let hybrid = meta_str(&doc.meta, "hybrid").unwrap_or("none");
    let author = meta_str(&doc.meta, "author");
    let year = meta_scalar(&doc.meta, "year");
    let taxon = meta_str(&doc.meta, "taxon");

    let mut parts = Vec::new();

    if let Some(g) = genus {
        let scientific = match (hybrid, epithet) {
            ("genus", Some(e)) => format!("× *{g} {e}*"),
            ("species", Some(e)) => format!("*{g}* × *{e}*"),
            (_, Some(e)) => format!("*{g} {e}*"),
            ("genus", None) => format!("× *{g}*"),
            (_, None) => format!("*{g}*"),
        };
        parts.push(scientific);

        if let (Some(rank), Some(infra)) = (infra_rank, infra_epithet) {
            parts.push(format!("{rank} *{infra}*"));
        }
        if let Some(cv) = cultivar {
            parts.push(format!("'{cv}'"));
        }
    } else if let Some(t) = taxon {
        // Höhere Ränge über Gattung (z. B. Familie) werden aufrecht gesetzt.
        parts.push(t.to_string());
    } else if let Some(first_alias) = doc.all_nodes().find_map(|node| match node {
        InlineNode::Alias { label, .. } => Some(label.as_str()),
        _ => None,
    }) {
        parts.push(first_alias.to_string());
    } else {
        let fallback = fallback_title?;
        parts.push(fallback.replace('_', " "));
    }

    if let Some(a) = author {
        parts.push(a.to_string());
    }
    if let Some(y) = year {
        parts.push(format!("({y})"));
    }

    Some(parts.join(" "))
}

fn render_inline_markdown(nodes: &[InlineNode]) -> String {
    let mut out = String::new();

    for node in nodes {
        match node {
            InlineNode::Text { text } => out.push_str(text),
            InlineNode::EntityRef { label, target } => match target {
                Some(t) if !t.eq_ignore_ascii_case(label) => {
                    out.push_str(&format!("{label} (*{t}*)"));
                }
                _ => out.push_str(label),
            },
            InlineNode::Alias { label, kind } => {
                let is_scientific_synonym = kind.as_deref().is_some_and(|k| {
                    k.eq_ignore_ascii_case("syn") || k.eq_ignore_ascii_case("bas")
                });
                if is_scientific_synonym {
                    out.push_str(&format!("*{label}*"));
                } else {
                    out.push_str(label);
                }
            }
            InlineNode::Attribute { key, value, unit } => match (value, unit) {
                (Some(val), Some(u)) => out.push_str(&format!("{key} ({val} {u})")),
                (Some(val), None) => out.push_str(&format!("{key} ({val})")),
                (None, _) => out.push_str(key),
            },
            InlineNode::Relation {
                relation_type,
                target,
            } => match target {
                Some(t) => out.push_str(&format!("{relation_type} (*{t}*)")),
                None => out.push_str(relation_type),
            },
        }
    }

    out
}

fn meta_str<'a>(meta: &'a crate::frontmatter::Metadata, key: &str) -> Option<&'a str> {
    meta.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

fn meta_scalar(meta: &crate::frontmatter::Metadata, key: &str) -> Option<String> {
    match meta.get(key)? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Erzeugt nach Postel's Law (streng beim Erzeugen) einen sauberen,
/// betriebssystemfreundlichen ASCII-Dateinamen mit Unterstrichen und ohne Punkte.
pub fn sanitize_filename(name: &str, extension: &str) -> String {
    let mut ascii = String::with_capacity(name.len());

    for ch in name.chars() {
        match ch {
            'ä' => ascii.push_str("ae"),
            'ö' => ascii.push_str("oe"),
            'ü' => ascii.push_str("ue"),
            'ß' => ascii.push_str("ss"),
            'Ä' => ascii.push_str("Ae"),
            'Ö' => ascii.push_str("Oe"),
            'Ü' => ascii.push_str("Ue"),
            c if c.is_ascii_alphanumeric() => ascii.push(c),
            ' ' | '-' | '_' | '/' => ascii.push('_'),
            // Punkte und Sonderzeichen werden im strikten Dateinamen bewusst weggelassen
            _ => {}
        }
    }

    // Mehrfache Unterstriche zusammenfassen und an den Rändern entfernen.
    let mut collapsed = String::with_capacity(ascii.len());
    let mut prev_underscore = false;
    for ch in ascii.chars() {
        if ch == '_' {
            if !prev_underscore && !collapsed.is_empty() {
                collapsed.push('_');
            }
            prev_underscore = true;
        } else {
            collapsed.push(ch);
            prev_underscore = false;
        }
    }
    let stem = collapsed.trim_end_matches('_');
    let stem = if stem.is_empty() { "unnamed" } else { stem };

    let ext = if extension.starts_with('.') {
        extension.to_string()
    } else {
        format!(".{extension}")
    };

    format!("{stem}{ext}")
}

/// Generiert ein sauberes, sofort gültiges `.taxo`-Grundgerüst für `taxo new "<Name>"`.
pub fn generate_new_template(name: &str) -> String {
    let trimmed = name.trim();
    let words: Vec<&str> = trimmed.split_whitespace().collect();

    let header = match words.as_slice() {
        [genus, epithet] => format!(
            "---\n\
             rank: species\n\
             parent: {genus}\n\
             genus: {genus}\n\
             epithet: {epithet}\n\
             lang: de\n\
             media:\n\
               default:\n\
                 author: \"\"\n\
                 license: \"CC-BY-SA 4.0\"\n\
             ---"
        ),
        [genus, epithet, infra_rank, infra_epithet]
            if matches!(*infra_rank, "subsp." | "var." | "f.") =>
        {
            format!(
                "---\n\
                 rank: {}\n\
                 parent: {genus} {epithet}\n\
                 genus: {genus}\n\
                 epithet: {epithet}\n\
                 infra_rank: {infra_rank}\n\
                 infra_epithet: {infra_epithet}\n\
                 lang: de\n\
                 media:\n\
                   default:\n\
                     author: \"\"\n\
                     license: \"CC-BY-SA 4.0\"\n\
                 ---",
                match *infra_rank {
                    "subsp." => "subsp",
                    "var." => "var",
                    _ => "forma",
                }
            )
        }
        [single] => format!(
            "---\n\
             rank: genus\n\
             parent: \"\"\n\
             genus: {single}\n\
             lang: de\n\
             media:\n\
               default:\n\
                 author: \"\"\n\
                 license: \"CC-BY-SA 4.0\"\n\
             ---"
        ),
        _ => format!(
            "---\n\
             rank: species\n\
             parent: \"\"\n\
             taxon: \"{trimmed}\"\n\
             lang: de\n\
             media:\n\
               default:\n\
                 author: \"\"\n\
                 license: \"CC-BY-SA 4.0\"\n\
             ---"
        ),
    };

    format!(
        "{header}\n\n\
         -- Neues TaxoLang-Dokument (v0.1.1)\n\n\
         == Beschreibung ==\n\
         Kurze Beschreibung von @{trimmed}{{{trimmed}}}.\n\n\
         == Merkmale & Standort ==\n\
         -- Beispiel: #Wuchshöhe{{20-40%m}}, #winterhart\n\n\
         > Hinweis: Eigene Beobachtungen oder Bestimmungshinweise.\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_quercus_robur_to_csv_and_tsv() {
        let doc = crate::parse_document(include_str!("../examples/Quercus_robur.taxo"))
            .expect("Quercus_robur.taxo sollte parsebar sein");

        let csv = to_csv(&doc);
        assert!(csv.starts_with("section,type,key,value,unit_or_kind\n"));
        assert!(csv.contains("Beschreibung,entity_ref,Stieleiche,Quercus robur,"));
        assert!(csv.contains("Beschreibung,attribute,Wuchshöhe,20-40,m"));
        assert!(csv.contains("Standort & Ökologie,attribute,Boden,\"feucht, lehmig\","));

        let tsv = to_tsv(&doc);
        assert!(tsv.starts_with("section\ttype\tkey\tvalue\tunit_or_kind\n"));
        assert!(tsv.contains("Beschreibung\tattribute\tWuchshöhe\t20-40\tm"));
    }

    #[test]
    fn exports_markdown_with_scientific_italic_typography() {
        let doc = crate::parse_document(include_str!("../examples/Quercus_robur.taxo"))
            .expect("Quercus_robur.taxo sollte parsebar sein");

        let md = to_markdown(&doc, Some("Quercus_robur"));

        // Wissenschaftlicher Artname kursiv, Autor + Jahr aufrecht
        assert!(md.starts_with("# *Quercus robur* L. (1753)"));
        assert!(md.contains("## Beschreibung"));
        // Synonym kursiv, Trivialname aufrecht
        assert!(md.contains("*Quercus pedunculata*"));
        assert!(md.contains("Sommereiche"));
        // Attribut mit Einheit lesbar formatiert
        assert!(md.contains("Wuchshöhe (20-40 m)"));
        // Markdown-Fett + Notiz-Blockquote erhalten
        assert!(md.contains("**winterhart**"));
        assert!(md.contains("> Bestimmungshinweis:"));
    }

    #[test]
    fn exports_warenkunde_markdown_without_biology_fields() {
        let doc = crate::parse_document(include_str!("../examples/Garam_Masala.taxo"))
            .expect("Garam_Masala.taxo sollte parsebar sein");

        let md = to_markdown(&doc, Some("Garam_Masala"));
        assert!(md.starts_with("# Garam Masala"));
        assert!(md.contains("## Charakter & Verwendung"));
        assert!(md.contains("> Rezepthinweis:"));
    }

    #[test]
    fn sanitizes_filenames_strictly_to_ascii_without_dots() {
        assert_eq!(
            sanitize_filename("Quercus robur", ".taxo"),
            "Quercus_robur.taxo"
        );
        assert_eq!(
            sanitize_filename("Quercus robur subsp. robur", ".taxo"),
            "Quercus_robur_subsp_robur.taxo"
        );
        assert_eq!(
            sanitize_filename("Olivenöl nativ extra", ".taxo"),
            "Olivenoel_nativ_extra.taxo"
        );
        assert_eq!(
            sanitize_filename("  Weiß-Tanne / Groß  ", "taxo"),
            "Weiss_Tanne_Gross.taxo"
        );
    }

    #[test]
    fn generated_new_template_parses_back_cleanly() {
        let template = generate_new_template("Quercus robur");
        let parsed = crate::parse_document(&template)
            .expect("Erzeugtes Grundgerüst muss sich direkt wieder parsen lassen");

        assert_eq!(parsed.meta["rank"], "species");
        assert_eq!(parsed.meta["genus"], "Quercus");
        assert_eq!(parsed.meta["epithet"], "robur");
        assert_eq!(parsed.meta["parent"], "Quercus");
        assert_eq!(parsed.sections.len(), 2);

        let subsp_template = generate_new_template("Quercus robur subsp. robur");
        let parsed_subsp =
            crate::parse_document(&subsp_template).expect("Unterart-Template muss parsebar sein");
        assert_eq!(parsed_subsp.meta["rank"], "subsp");
        assert_eq!(parsed_subsp.meta["infra_rank"], "subsp.");
        assert_eq!(parsed_subsp.meta["infra_epithet"], "robur");
    }
}

//! Fließtext-Parser für TaxoLang.
//!
//! Verarbeitet den Textkörper nach dem YAML-Frontmatter:
//! - Mehrzeilige Blockkommentare (`[- ... -]`) und Zeilenkommentare (`-- ...`)
//! - Abschnittsüberschriften (`== Abschnittsname ==`)
//! - Notiz-Blöcke (`> Text`) und normale Textabsätze
//! - Die vier Inline-Sigils (`@`, `~`, `#`, `&`) inkl. Prozent-Regel und Escaping

use crate::ParseError;
use crate::ast::{Block, InlineNode, Section};

/// Parst den Fließtext-Körper eines TaxoLang-Dokuments in strukturierte [`Section`]s.
pub fn parse_body(body: &str) -> Result<Vec<Section>, ParseError> {
    let without_block_comments = strip_block_comments(body)?;

    let mut sections: Vec<Section> = Vec::new();
    let mut current_title: Option<String> = None;
    let mut current_blocks: Vec<Block> = Vec::new();
    let mut pending_paragraph: Vec<String> = Vec::new();
    let mut pending_note: Vec<String> = Vec::new();

    for raw_line in without_block_comments.lines() {
        let line = strip_line_comment(raw_line);
        let trimmed = line.trim();

        if trimmed.is_empty() {
            flush_paragraph(&mut pending_paragraph, &mut current_blocks);
            flush_note(&mut pending_note, &mut current_blocks);
            continue;
        }

        if let Some(heading) = parse_section_heading(trimmed) {
            flush_paragraph(&mut pending_paragraph, &mut current_blocks);
            flush_note(&mut pending_note, &mut current_blocks);
            push_section_if_non_empty(&mut sections, current_title.take(), &mut current_blocks);
            current_title = Some(heading.to_string());
            continue;
        }

        if let Some(note_rest) = trimmed.strip_prefix('>') {
            flush_paragraph(&mut pending_paragraph, &mut current_blocks);
            let note_text = note_rest.trim();
            if !note_text.is_empty() {
                pending_note.push(note_text.to_string());
            }
            continue;
        }

        flush_note(&mut pending_note, &mut current_blocks);
        pending_paragraph.push(trimmed.to_string());
    }

    flush_paragraph(&mut pending_paragraph, &mut current_blocks);
    flush_note(&mut pending_note, &mut current_blocks);
    push_section_if_non_empty(&mut sections, current_title, &mut current_blocks);

    Ok(sections)
}

/// Entfernt mehrzeilige Blockkommentare (`[- ... -]`).
///
/// Ein mit Backslash geschütztes `\[-` wird nicht als Kommentarstart behandelt.
pub(crate) fn strip_block_comments(input: &str) -> Result<String, ParseError> {
    let mut output = String::with_capacity(input.len());
    let mut i = 0;

    while i < input.len() {
        let rest = &input[i..];

        // Escaped `\[-` unverändert durchreichen (wird später beim Inline-Escaping aufgelöst).
        if rest.starts_with("\\[-") {
            output.push_str("\\[-");
            i += 3;
            continue;
        }

        if let Some(after_open) = rest.strip_prefix("[-") {
            if let Some(close_pos) = after_open.find("-]") {
                i += 2 + close_pos + 2;
                continue;
            }
            return Err(ParseError::UnclosedBlockComment);
        }

        let ch = rest
            .chars()
            .next()
            .expect("Index liegt innerhalb von input");
        output.push(ch);
        i += ch.len_utf8();
    }

    Ok(output)
}

/// Entfernt einzeilige Kommentare (`-- ...`) am Zeilenanfang oder nach Whitespace.
///
/// Innerhalb von `{...}` oder bei Escaping (`\--`) bleibt `--` erhalten.
pub(crate) fn strip_line_comment(line: &str) -> &str {
    if line.trim_start().starts_with("--") {
        return "";
    }

    let mut brace_depth: usize = 0;
    let mut prev_was_escape = false;
    let mut prev_was_whitespace = false;

    for (idx, ch) in line.char_indices() {
        if prev_was_escape {
            prev_was_escape = false;
            prev_was_whitespace = false;
            continue;
        }

        if ch == '\\' {
            prev_was_escape = true;
            prev_was_whitespace = false;
            continue;
        }

        match ch {
            '{' => brace_depth += 1,
            '}' => brace_depth = brace_depth.saturating_sub(1),
            '-' if brace_depth == 0 && prev_was_whitespace => {
                let rest = &line[idx..];
                if let Some(after_dashes) = rest.strip_prefix("--")
                    && (after_dashes.is_empty() || after_dashes.starts_with(char::is_whitespace))
                {
                    return line[..idx].trim_end();
                }
            }
            _ => {}
        }

        prev_was_whitespace = ch.is_whitespace();
    }

    line
}

/// Erkennt Abschnittsüberschriften im Format `== Abschnittsname ==`.
pub(crate) fn parse_section_heading(trimmed_line: &str) -> Option<&str> {
    let inner = trimmed_line.strip_prefix("==")?.strip_suffix("==")?.trim();
    if inner.is_empty() {
        return None;
    }
    Some(inner)
}

fn flush_paragraph(pending: &mut Vec<String>, blocks: &mut Vec<Block>) {
    if pending.is_empty() {
        return;
    }
    let joined = pending.join(" ");
    pending.clear();
    let nodes = parse_inline(&joined);
    if !nodes.is_empty() {
        blocks.push(Block::Paragraph { nodes });
    }
}

fn flush_note(pending: &mut Vec<String>, blocks: &mut Vec<Block>) {
    if pending.is_empty() {
        return;
    }
    let joined = pending.join(" ");
    pending.clear();
    let nodes = parse_inline(&joined);
    if !nodes.is_empty() {
        blocks.push(Block::Note { nodes });
    }
}

fn push_section_if_non_empty(
    sections: &mut Vec<Section>,
    title: Option<String>,
    blocks: &mut Vec<Block>,
) {
    if title.is_some() || !blocks.is_empty() {
        sections.push(Section {
            title,
            blocks: std::mem::take(blocks),
        });
    }
}

/// Parst Inline-Text mit den vier Sigils (`@`, `~`, `#`, `&`) und Backslash-Escaping.
pub fn parse_inline(text: &str) -> Vec<InlineNode> {
    let mut nodes: Vec<InlineNode> = Vec::new();
    let mut text_buf = String::new();
    let mut i = 0;

    while i < text.len() {
        let rest = &text[i..];
        let ch = rest.chars().next().expect("Index liegt innerhalb von text");

        // Escaping: \@, \~, \#, \&, \{, \}, \\, \[, \-
        if ch == '\\'
            && let Some(next_ch) = rest[1..].chars().next()
            && is_escapable(next_ch)
        {
            text_buf.push(next_ch);
            i += 1 + next_ch.len_utf8();
            continue;
        }

        // Sigil-Erkennung nur, wenn das Zeichen davor nicht Teil eines Wortes ist
        // (verhindert z. B. Fehlinterpretationen bei E-Mail-Adressen wie max@example.com).
        if matches!(ch, '@' | '~' | '#' | '&') {
            let prev_is_alnum = text[..i]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric);

            if !prev_is_alnum
                && let Some((node, consumed)) = try_parse_sigil(ch, &rest[ch.len_utf8()..])
            {
                flush_text(&mut text_buf, &mut nodes);
                nodes.push(node);
                i += ch.len_utf8() + consumed;
                continue;
            }
        }

        text_buf.push(ch);
        i += ch.len_utf8();
    }

    flush_text(&mut text_buf, &mut nodes);
    nodes
}

fn flush_text(text_buf: &mut String, nodes: &mut Vec<InlineNode>) {
    if !text_buf.is_empty() {
        nodes.push(InlineNode::Text {
            text: std::mem::take(text_buf),
        });
    }
}

fn is_escapable(ch: char) -> bool {
    matches!(ch, '@' | '~' | '#' | '&' | '{' | '}' | '\\' | '[' | '-')
}

fn is_label_start(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn is_braced_label_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '-' | ' ' | '.' | '\'' | '’')
}

/// Versucht ab `rest` (direkt nach dem Sigil-Zeichen) entweder `Label{arg}`
/// oder ein einzelnes Wort `Label` zu parsen.
fn try_parse_sigil(sigil: char, rest: &str) -> Option<(InlineNode, usize)> {
    let first = rest.chars().next()?;
    if !is_label_start(first) {
        return None;
    }

    // Versuch 1: Klammer-Form `Label{inhalt}` (erlaubt auch mehrwortige Labels)
    if let Some((label, arg, consumed)) = try_parse_braced_sigil(rest) {
        return Some((build_sigil_node(sigil, label, Some(arg)), consumed));
    }

    // Versuch 2: Kurzform ohne `{}` bis zum nächsten Leer- oder Satzzeichen
    let end = scan_unbraced_label_end(rest);
    if end == 0 {
        return None;
    }

    let label = rest[..end].to_string();
    Some((build_sigil_node(sigil, label, None), end))
}

fn try_parse_braced_sigil(rest: &str) -> Option<(String, String, usize)> {
    let mut brace_start = None;

    for (idx, ch) in rest.char_indices() {
        if ch == '{' {
            brace_start = Some(idx);
            break;
        }
        if !is_braced_label_char(ch) {
            return None;
        }
    }

    let brace_start = brace_start?;
    let label = rest[..brace_start].trim_end();
    if label.is_empty() {
        return None;
    }

    // Inhalt zwischen `{` und der passenden schließenden `}` lesen (mit Escaping).
    let mut arg = String::new();
    let mut i = brace_start + 1;

    while i < rest.len() {
        let slice = &rest[i..];
        let ch = slice.chars().next()?;

        if ch == '\\'
            && let Some(next_ch) = slice[1..].chars().next()
            && matches!(next_ch, '{' | '}' | '\\')
        {
            arg.push(next_ch);
            i += 1 + next_ch.len_utf8();
            continue;
        }

        if ch == '}' {
            let consumed = i + 1;
            return Some((label.to_string(), arg.trim().to_string(), consumed));
        }

        arg.push(ch);
        i += ch.len_utf8();
    }

    // Kein schließendes `}` gefunden → Rückfall auf klammerloses Sigil
    None
}

fn scan_unbraced_label_end(rest: &str) -> usize {
    let mut end = 0;

    for (idx, ch) in rest.char_indices() {
        if ch.is_alphanumeric() || ch == '_' {
            end = idx + ch.len_utf8();
        } else if ch == '-' {
            // Bindestrich nur als Wortbestandteil zulassen, wenn direkt ein Buchstabe/Zahl folgt.
            let next_is_alnum = rest[idx + 1..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric);
            if next_is_alnum {
                end = idx + 1;
            } else {
                break;
            }
        } else {
            break;
        }
    }

    end
}

fn build_sigil_node(sigil: char, label: String, arg: Option<String>) -> InlineNode {
    match sigil {
        '@' => InlineNode::EntityRef { label, target: arg },
        '~' => InlineNode::Alias { label, kind: arg },
        '#' => {
            let (value, unit) = match arg {
                Some(raw) => split_attribute_value_unit(&raw),
                None => (None, None),
            };
            InlineNode::Attribute {
                key: label,
                value,
                unit,
            }
        }
        '&' => InlineNode::Relation {
            relation_type: label,
            target: arg,
        },
        _ => unreachable!("build_sigil_node wird nur für @, ~, #, & aufgerufen"),
    }
}

/// Trennt bei `#Key{wert%einheit}` nach der Prozent-Regel immer nur am **ersten** `%`.
///
/// Dadurch wird `#Luftfeuchtigkeit{60-80%%}` automatisch zu
/// `value = Some("60-80")` und `unit = Some("%")`.
fn split_attribute_value_unit(raw: &str) -> (Option<String>, Option<String>) {
    if raw.is_empty() {
        return (None, None);
    }

    if let Some((val, unit)) = raw.split_once('%') {
        let val = val.trim();
        let unit = unit.trim();
        if !unit.is_empty() {
            return (Some(val.to_string()), Some(unit.to_string()));
        }
    }

    (Some(raw.to_string()), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sections_paragraphs_and_notes() {
        let input = "\
Einleitender Absatz vor dem ersten Abschnitt.

== Beschreibung ==
Erster Absatz Zeile 1
Erster Absatz Zeile 2

> Hinweis mit #winterhart.
> Zweite Notizzeile.
";
        let sections = parse_body(input).expect("Body sollte parsebar sein");
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].title, None);
        assert_eq!(sections[0].blocks.len(), 1);

        assert_eq!(sections[1].title.as_deref(), Some("Beschreibung"));
        assert_eq!(sections[1].blocks.len(), 2);
        assert!(matches!(sections[1].blocks[0], Block::Paragraph { .. }));
        assert!(matches!(sections[1].blocks[1], Block::Note { .. }));
        assert!(
            sections[1].blocks[1]
                .nodes()
                .contains(&InlineNode::Attribute {
                    key: "winterhart".to_string(),
                    value: None,
                    unit: None,
                })
        );
    }

    #[test]
    fn strips_line_and_block_comments() {
        let input = "\
-- Kommentarzeile am Anfang
[-
  Mehrzeiliger
  Blockkommentar
-]
== Test ==
Sichtbarer Text -- Inline-Kommentar
Wert mit #Code{A -- B} und \\-- sichtbar und \\[- kein Kommentar.
";
        let sections = parse_body(input).expect("Kommentare sollten entfernt werden");
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].title.as_deref(), Some("Test"));

        let nodes = sections[0].blocks[0].nodes();
        let all_text: String = nodes
            .iter()
            .filter_map(|n| match n {
                InlineNode::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();

        assert!(!all_text.contains("Kommentarzeile"));
        assert!(!all_text.contains("Blockkommentar"));
        assert!(!all_text.contains("Inline-Kommentar"));
        assert!(all_text.contains("-- sichtbar"));
        assert!(all_text.contains("[- kein Kommentar."));
        assert!(nodes.contains(&InlineNode::Attribute {
            key: "Code".to_string(),
            value: Some("A -- B".to_string()),
            unit: None,
        }));
    }

    #[test]
    fn errors_on_unclosed_block_comment() {
        let err = parse_body("Text [- nicht geschlossen").expect_err("Muss fehlschlagen");
        assert!(matches!(err, ParseError::UnclosedBlockComment));
    }

    #[test]
    fn parses_all_four_sigils_and_multiword_labels() {
        let nodes = parse_inline(
            "Die @Weißblütige Blutblume{Haemanthus albiflos} (~Quercus robur subsp. robur{syn}) \
             hat #Wuchshöhe{20-40%m}, ist **#winterhart** und bildet &Mykorrhiza{Boletus edulis}.",
        );

        assert!(nodes.contains(&InlineNode::EntityRef {
            label: "Weißblütige Blutblume".to_string(),
            target: Some("Haemanthus albiflos".to_string()),
        }));
        assert!(nodes.contains(&InlineNode::Alias {
            label: "Quercus robur subsp. robur".to_string(),
            kind: Some("syn".to_string()),
        }));
        assert!(nodes.contains(&InlineNode::Attribute {
            key: "Wuchshöhe".to_string(),
            value: Some("20-40".to_string()),
            unit: Some("m".to_string()),
        }));
        assert!(nodes.contains(&InlineNode::Attribute {
            key: "winterhart".to_string(),
            value: None,
            unit: None,
        }));
        assert!(nodes.contains(&InlineNode::Relation {
            relation_type: "Mykorrhiza".to_string(),
            target: Some("Boletus edulis".to_string()),
        }));
    }

    #[test]
    fn applies_percent_rule_for_humidity_and_units() {
        let nodes = parse_inline("Benötigt #Luftfeuchtigkeit{60-80%%} und #Temperatur{10-22%°C}.");

        assert!(nodes.contains(&InlineNode::Attribute {
            key: "Luftfeuchtigkeit".to_string(),
            value: Some("60-80".to_string()),
            unit: Some("%".to_string()),
        }));
        assert!(nodes.contains(&InlineNode::Attribute {
            key: "Temperatur".to_string(),
            value: Some("10-22".to_string()),
            unit: Some("°C".to_string()),
        }));
    }

    #[test]
    fn handles_escaping_and_non_sigil_punctuation() {
        let nodes = parse_inline(
            r"Kontakt max@example.com, Büro & Garten, \@keinRef \#keinTag \~keinAlias \&keineRel.",
        );

        assert_eq!(
            nodes,
            vec![InlineNode::Text {
                text: "Kontakt max@example.com, Büro & Garten, @keinRef #keinTag ~keinAlias &keineRel."
                    .to_string(),
            }]
        );
    }

    #[test]
    fn unbraced_sigil_does_not_steal_later_braces() {
        let nodes = parse_inline("Sie ist #winterhart und hat #Wuchshöhe{20-40%m}.");

        assert!(nodes.contains(&InlineNode::Attribute {
            key: "winterhart".to_string(),
            value: None,
            unit: None,
        }));
        assert!(nodes.contains(&InlineNode::Attribute {
            key: "Wuchshöhe".to_string(),
            value: Some("20-40".to_string()),
            unit: Some("m".to_string()),
        }));
    }
}

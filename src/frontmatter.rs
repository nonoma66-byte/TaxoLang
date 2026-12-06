//! Trennung und Einlesen des optionalen YAML-Frontmatters.
//!
//! Das Frontmatter steht ganz am Anfang einer Datei und wird oben und unten
//! von einer eigenen `---`-Zeile begrenzt. Alles danach ist der Fließtext-Körper.

use std::collections::BTreeMap;

use crate::ParseError;

/// Generische Schlüssel-Wert-Map für beliebige Frontmatter-Metadaten.
///
/// `BTreeMap` sortiert Schlüssel deterministisch (alphabetisch), was
/// reproduzierbare JSON-Ausgaben und stabile Tests garantiert.
pub type Metadata = BTreeMap<String, serde_json::Value>;

/// Trennt das optionale YAML-Frontmatter vom Fließtext-Körper und parst es
/// in eine generische [`Metadata`]-Map.
///
/// Gibt `(meta, body)` zurück, wobei `body` ein Slice in den ursprünglichen
/// Eingabetext bleibt (ohne unnötiges Kopieren).
pub fn extract_frontmatter(input: &str) -> Result<(Metadata, &str), ParseError> {
    let (yaml_part, body) = split_frontmatter(input)?;

    let Some(yaml_str) = yaml_part else {
        return Ok((Metadata::new(), body));
    };

    let meta = parse_yaml_mapping(yaml_str)?;
    Ok((meta, body))
}

/// Zerlegt den Quelltext anhand der `---`-Trennlinien in `(Option<yaml>, body)`.
fn split_frontmatter(input: &str) -> Result<(Option<&str>, &str), ParseError> {
    // Toleranz (Postel's Law): Eventuelles UTF-8-BOM am Dateianfang entfernen.
    let input = input.strip_prefix('\u{FEFF}').unwrap_or(input);

    let (first_line, rest) = match input.split_once('\n') {
        Some((line, rest)) => (line, rest),
        None => (input, ""),
    };

    // Beginnt die Datei nicht mit `---`, gibt es kein Frontmatter.
    if first_line.trim_end_matches('\r').trim() != "---" {
        return Ok((None, input));
    }

    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']).trim();
        if trimmed == "---" {
            let yaml_part = &rest[..offset];
            let body_part = &rest[offset + line.len()..];
            return Ok((Some(yaml_part), body_part));
        }
        offset += line.len();
    }

    Err(ParseError::UnclosedFrontmatter)
}

/// Parst einen YAML-Textabschnitt in eine generische Schlüssel-Wert-Map.
fn parse_yaml_mapping(yaml_str: &str) -> Result<Metadata, ParseError> {
    let value: serde_yaml::Value = serde_yaml::from_str(yaml_str)?;

    match value {
        // Leeres Frontmatter (z. B. nur Leerzeilen oder YAML-Kommentare)
        serde_yaml::Value::Null => Ok(Metadata::new()),
        // Reguläres Schlüssel-Wert-Mapping in JSON-kompatible Struktur überführen
        serde_yaml::Value::Mapping(_) => {
            let map: Metadata = serde_yaml::from_value(value)?;
            Ok(map)
        }
        // Listen, Skalare usw. auf oberster Ebene sind kein gültiges Frontmatter
        _ => Err(ParseError::FrontmatterNotAMapping),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn extracts_standard_lf_frontmatter() {
        let input = "---\nrank: species\nyear: 1753\n---\n\n== Beschreibung ==\nText.";
        let (meta, body) = extract_frontmatter(input).expect("Frontmatter sollte gültig sein");

        assert_eq!(meta.get("rank"), Some(&json!("species")));
        assert_eq!(meta.get("year"), Some(&json!(1753)));
        assert_eq!(body, "\n== Beschreibung ==\nText.");
    }

    #[test]
    fn handles_crlf_and_trailing_spaces_on_delimiters() {
        let input = "---  \r\nkind: oil\r\n--- \r\n== Text ==\r\nInhalt";
        let (meta, body) = extract_frontmatter(input).expect("CRLF-Frontmatter sollte klappen");

        assert_eq!(meta.get("kind"), Some(&json!("oil")));
        assert_eq!(body, "== Text ==\r\nInhalt");
    }

    #[test]
    fn strips_utf8_bom_tolerantly() {
        let input = "\u{FEFF}---\nlang: de\n---\nHallo";
        let (meta, body) = extract_frontmatter(input).expect("BOM sollte toleriert werden");

        assert_eq!(meta.get("lang"), Some(&json!("de")));
        assert_eq!(body, "Hallo");
    }

    #[test]
    fn allows_document_without_frontmatter() {
        let input = "== Beschreibung ==\n---\nNormaler Text mit Trennlinie.";
        let (meta, body) = extract_frontmatter(input).expect("Fehlendes Frontmatter ist erlaubt");

        assert!(meta.is_empty());
        assert_eq!(body, input);
    }

    #[test]
    fn handles_empty_frontmatter() {
        let input = "---\n# Nur ein YAML-Kommentar\n---\nText";
        let (meta, body) = extract_frontmatter(input).expect("Leeres Frontmatter ist erlaubt");

        assert!(meta.is_empty());
        assert_eq!(body, "Text");
    }

    #[test]
    fn handles_closing_delimiter_without_trailing_newline() {
        let input = "---\nrank: genus\n---";
        let (meta, body) = extract_frontmatter(input).expect("Ohne Newline am Ende gültig");

        assert_eq!(meta.get("rank"), Some(&json!("genus")));
        assert_eq!(body, "");
    }

    #[test]
    fn errors_on_unclosed_frontmatter() {
        let input = "---\nrank: species\n== Beschreibung ==";
        let err = extract_frontmatter(input).expect_err("Unabgeschlossen muss fehlschlagen");

        assert!(matches!(err, ParseError::UnclosedFrontmatter));
    }

    #[test]
    fn errors_when_frontmatter_is_not_a_mapping() {
        let input = "---\n- Eintrag 1\n- Eintrag 2\n---\nText";
        let err = extract_frontmatter(input).expect_err("Liste auf Top-Level ist ungültig");

        assert!(matches!(err, ParseError::FrontmatterNotAMapping));
    }

    #[test]
    fn errors_on_invalid_yaml_syntax() {
        let input = "---\nrank: [unclosed\n---\nText";
        let err = extract_frontmatter(input).expect_err("Kaputtes YAML muss fehlschlagen");

        assert!(matches!(err, ParseError::InvalidYaml(_)));
    }
}

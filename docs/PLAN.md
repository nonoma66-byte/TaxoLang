# TaxoLang – Technical Plan

*Dieses Dokument beschreibt die konkrete technische Umsetzung der Spezifikation.*

## 1. Technologie-Stack
- **Core-Library & CLI:** Rust (schnell, typsicher, ein einzelnes ausführbares Binary).
- **Parser-Engine:** `pest` (PEG-Grammatik) oder `chumsky` für den Fließtext; `serde` + `serde_yaml` (Frontmatter), `toml` (Profile), `serde_json` / `csv` (Export).
- **CLI-Argumente:** `clap` (Derive-API).
- **Python-Anbindung (für SchreibmaschinePY):** Späteres Packaging des Rust-Kerns via `PyO3` und `maturin`.

## 2. Architektur-Module (Rust Workspace / Crates)
1. **Core-Parser (`taxo-core`):**
   - Zerlegt Dateien in einen generischen AST (`GenericDocument` mit `meta`, `sections`, `nodes`, `media`).
   - Implementiert die Sigils als neutrale Knoten (`EntityRef`, `Alias`, `Attribute`, `Relation`).
   - Liest Bilddateinamen **von rechts nach links** (Endung → optionale Nummer → Suffix → Basisname), um Punkte im Basisnamen sauber abzufangen.
   - Normalisiert Basisnamen beim Abgleich (lowercase, Leerzeichen/Bindestriche → Unterstrich).
2. **Profil-Engine:**
   - Lädt `.profile.toml` entlang der 5-Stufen-Kaskade.
   - Standardprofile (z. B. `profiles/biologie.profile.toml`) werden per `include_str!` direkt ins Binary eingebettet.
   - Generischer Validator prüft Frontmatter-Felder, erlaubte Relationen und Bildmetadaten (`require_metadata`, `missing_fallback`).
3. **Referenz-CLI (`taxo`):**
   - `taxo parse <pfad> [--format json|csv|tsv|md]` → Ausgabe auf `stdout`.
   - `taxo check <ordner> [--strict]` → Validierung, Link-Check, Zirkelbezüge, Medien-Warnungen.
   - `taxo tree <ordner>` → ASCII-Stammbaum auf `stdout`.
   - `taxo new "<Name>"` → Generiert sauberes `.taxo`-Grundgerüst (ASCII-Dateiname mit Unterstrichen, ohne Punkte) auf `stdout`.

## 3. Ausblick v0.2 (bewusst zurückgestellt)
- Gemeinsame Rust-Hilfsfunktion für `add-image` (Dateiname normalisieren, nächste freie Suffix-Nummer ermitteln, YAML-Schnipsel erzeugen) – nutzbar per CLI und über `PyO3` in grafischen Apps.
- Unterstützung für `.taxo.list` und `.taxo.inv`.
- `taxo init <profil>` zum Ausschreiben eingebetteter Standardprofile.

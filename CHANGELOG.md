# Changelog

Alle nennenswerten Änderungen an **TaxoLang** werden in dieser Datei dokumentiert.
Das Projekt folgt [Semantic Versioning](https://semver.org/lang/de/).

---

## [0.2.0] – 2026-12-13

### Neu
- **Graph- & Mermaid-Export für `taxo tree`:**
  - `--format json` liefert einen redundanzfreien, flachen Graph (`roots`, `nodes` mit `parents` & `children`, `cycles`) – auch bei Mehrfach-Eltern (`parents:`) ohne Knoten-Duplikate.
  - `--format mermaid` erzeugt ein direkt einbettbares `flowchart TD`-Diagramm mit keyword-sicheren Knoten-IDs (`n_<id>`).
  - `--profile <pfad>` unterstützt auch bei `taxo tree` benutzerdefinierte Dateiendungen aus `.profile.toml`.
- **Standardprofile ausschreiben (`taxo init`):**
  - Alle vier Fachprofile (`biologie`, `warenkunde`, `screen`, `kosmos`) sind per `include_str!` direkt ins Binary eingebettet.
  - `taxo init --list`, schreibfreie Ausgabe auf `stdout` (`taxo init <profil>`) sowie gezieltes Ausschreiben mit `-o <pfad>` (schützt bestehende Dateien ohne `--force`).
- **Bild-Assistent (`taxo add-image` & wiederverwendbare Kernlogik):**
  - Normalisiert Suffixe strikt (ASCII-Kleinschreibung, Umlaut-Transliteration), ermittelt die nächste freie Suffix-Nummer (`<basis>.<suffix>[.<n>].<ext>`) und erzeugt ein gebrauchsfertiges YAML-Schnipsel.
  - Standardmäßig schreibfrei im Plan-Modus (`--format text|json`); optionales Kopieren (`--copy`) oder Verschieben (`--move`, inkl. Laufwerks-Fallback unter Windows) ohne Überschreiben.
- **Nebenformate `.taxo.list` (Listen) und `.taxo.inv` (Bestände & Inventare):**
  - Gemeinsame, profilneutrale Posten-Grammatik mit optionaler Checkbox (`[ ]`/`[x]`), optionaler Inventar-ID (`[INV-001]`), optionaler Stückzahl (`2x`, `1,5x`), allen vier Inline-Sigils und eingerückten Folgezeilen (`  > Notiz`).
  - Automatische Erkennung in `taxo parse <datei>` (`json`, `csv`, `tsv`, `md`); `taxo parse <ordner>` bleibt sauber auf Stammdateien.
  - `taxo check <ordner>` prüft zusätzlich alle `.taxo.list`- und `.taxo.inv`-Dateien auf Syntax, tote `@`/`&`-Verweise (inkl. Alias-Fallback) sowie doppelte Inventar-IDs.
- **Python-Bindings via `PyO3` / `maturin` (`bindings/python/`):**
  - Eigenständiges Python-Paket `taxolang` (`abi3` für Python ≥ 3.9, inkl. Type-Stubs `taxolang.pyi` und Testsuite) – gedacht für **SchreibmaschinePY** und **Kochmaschine**, ohne den statischen Rust-CLI-Build von Python abhängig zu machen.
- **Neue Fachprofile & Beispiele:**
  - `profiles/screen.profile.toml` (Screenmaschine), `profiles/kosmos.profile.toml` (Projekt-Kosmos) sowie `examples/TaxoLang_Kern.taxo`.
- **CLI-Hilfe:** Eingebaute Übersicht (`taxo --help` / `taxo <befehl> --help`) inkl. Leitspruch *„developed by Gemini and an Human“*.

### Geändert & Dokumentation
- Spezifikation (`docs/SPEC.md`), Architektur-Dokumentation und `README.md` auf `v0.2.0` aktualisiert.
- Alle 88 Rust-Tests sowie 5 Python-Integrationstests, `cargo fmt`, `cargo clippy -D warnings` und `cargo doc --no-deps` grün.

---

## [0.1.1] – 2026-12-08

### Neu
- Sammlungs-Export über `taxo parse <ordner>` (JSON mit `id`, `normalized_id` und normalisierten `/`-Pfaden, CSV/TSV mit `document`-Spalte, Markdown).
- Automatisierte GitHub Actions Workflows für CI (`.github/workflows/ci.yml`) und statische Release-Binaries für Linux `musl` & Windows `msvc` (`.github/workflows/release.yml`).

---

## [0.1.0] – 2026-12-06

### Neu
- Erste vollständige, schreibfreie Referenz-CLI (`taxo`) und generischer Rust-Core-Parser:
  - YAML-Frontmatter, `== Abschnitte ==`, Kommentare (`--`, `[- ... -]`), Notizen (`>`), die vier Inline-Sigils (`@`, `~`, `#`, `&`) inkl. Prozent-Regel (`60-80%%`) und Escaping.
  - Rekursiver Ordner-Scan, Rechts-nach-links-Medienzuordnung inkl. 3-stufiger Metadaten-Vererbung.
  - 5-Stufen-Profil-Kaskade mit eingebettetem Standardprofil `biologie.profile.toml` sowie `warenkunde.profile.toml`.
  - Befehle `taxo parse` (`json`, `csv`, `tsv`, `md`), `taxo check [--strict]`, `taxo tree` (ASCII) und `taxo new`.

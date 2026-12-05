# GEMINI.md – Projektkontext & Arbeitsregeln für TaxoLang

Dieses Dokument steuert die Zusammenarbeit mit KI-Assistenten (Gemini CLI, IDE-Agents, Chat) in diesem Repository.

## 1. Projekt-Überblick
**TaxoLang** ist ein menschenlesbares, langzeitstabiles Klartext-Format (`.taxo`) für biologische Taxonomien, Sammlungen und Archive – angetrieben von einem generischen, profilbasierten Parser in Rust.

## 2. Verbindliche Quellen (Single Source of Truth)
Vor jeder Architektur-Entscheidung oder Code-Änderung müssen diese Dokumente beachtet werden:
- `CONSTITUTION.md` – Unverrückbare Grundprinzipien (niemals verletzen!).
- `docs/SPEC.md` – Fachliche Spezifikation (das **Was & Warum**, sprachneutral).
- `docs/PLAN.md` – Technische Architektur (das **Wie**, Rust/CLI/PyO3).
- `docs/TASKS.md` – Aktuelle Arbeitspakete in kleinen vertikalen Schnitten.
- `profiles/biologie.profile.toml` – Standard-Fachprofil.
- `examples/` – Echte Referenz- und Testdateien (`Quercus_robur.taxo`, `Haemanthus_albiflos.taxo`).

## 3. Eiserne Projekt-Grenzen
- **Keine Fachlogik im Core-Parser:** Der Rust-Kern kennt nur Frontmatter, `== Abschnitte ==`, Kommentare (`--`, `[- ... -]`), Notizen (`>`), die vier Sigils (`@`, `~`, `#`, `&`) und Dateizuordnungen. Alles Biologische lebt ausschließlich in `.profile.toml`.
- **Kein EXIF/IPTC/XMP im Kern:** Bildmetadaten kommen ausschließlich aus der `.profile.toml` und dem YAML-Frontmatter (`media:`).
- **v0.1 ist strikt schreibfrei:** Die CLI verändert niemals bestehende Nutzerdateien. Ausgabe auf `stdout`, Warnungen/Fehler auf `stderr`.
- **Postel’s Law:** Streng beim Erzeugen (`taxo new`), tolerant beim Einlesen (case-insensitive Endungen/Suffixe, Rechts-nach-links-Parsing für Bildnamen, Leerzeichen-Toleranz).
- **Spec-Driven Development:** Bei Verhaltensänderungen zuerst `docs/SPEC.md` aktualisieren, dann den Code anpassen. Kein ungefragtes Vorziehen von v0.2-Features (`.taxo.list`, `.taxo.inv`, `add-image`).

## 4. Arbeitsweise & Rust-Coaching
- **Sprache:** Kommunikation und Code-Kommentare auf **Deutsch**; Bezeichner im Code (Structs, Funktionen, CLI-Flags, JSON-Keys) sauber auf **Englisch**.
- **Lernbegleitend in Rust:** Der Maintainer kommt aus der Praxis (Python, PHP, früher Pascal) und arbeitet sich neu in Rust ein. Deshalb:
  - Immer in **kleinen, eigenständig testbaren vertikalen Schnitten** gemäß `docs/TASKS.md` vorgehen – keine riesigen Code-Blöcke auf einmal.
  - Idiomatisches, klares Rust schreiben (keine unnötige Makro-Magie oder überkomplizierte Lifetimes, wenn es einfach geht).
  - Neue Rust-Konzepte (z. B. Ownership, `Option`/`Result`, `match`, Traits) kurz und verständlich im Kontext erklären.
- **Testpflicht:** Jede Parser-Erweiterung wird direkt mit Unit-Tests und gegen die realen Dateien in `examples/` (inkl. Edge-Cases wie `#Luftfeuchtigkeit{60-80%%}` und `subsp.`-Punkten) geprüft.
- **Sauberer Code:** Vor jedem Commit `cargo test`, `cargo fmt --check` und `cargo clippy` ausführen.

# TaxoLang – Tasks (v0.1)

Jeder Task ist ein kleiner, eigenständig testbarer vertikaler Schnitt. Der nächste Task startet erst, wenn der aktuelle sauber getestet ist.

## Phase 0: Fundament (ohne Code)
- [x] **T0.1:** Repository mit `CONSTITUTION.md`, `docs/SPEC.md`, `docs/PLAN.md`, `docs/TASKS.md` anlegen.
- [x] **T0.2:** `profiles/biologie.profile.toml` sowie die zwei Testdateien `examples/Quercus_robur.taxo` und `examples/Haemanthus_albiflos.taxo` committen.

## Phase 1: Erster vertikaler Schnitt (Single-File-Parser)
- [x] **T1.1:** Rust-Projekt anlegen (`cargo init --name taxo`), Dependencies (`clap`, `serde`, `serde_json`, `serde_yaml`) hinzufügen.
- [x] **T1.2:** YAML-Frontmatter vom Fließtext trennen und als generische Map einlesen.
- [x] **T1.3:** Fließtext-Parser für `== Abschnitte ==`, Kommentare (`--`, `[- ... -]`), Notizen (`>`) und die vier Sigils (`@`, `~`, `#`, `&`) inkl. Prozent-Regel (`60-80%%`) und Escaping umsetzen.
- [x] **T1.4:** `taxo parse <datei>` gibt das geparste Dokument als JSON auf `stdout` aus – getestet an beiden `examples/*.taxo`-Dateien.

## Phase 2: Ordner, Medien & Stammbaum
- [x] **T2.1:** Rekursiver Ordner-Scan + Eindeutigkeitsprüfung der Dateinamen.
- [x] **T2.2:** Case-insensitive Medien-Zuordnung (Rechts-nach-links-Parsing) inkl. Vererbungskette für `media:`-Metadaten.
- [x] **T2.3:** `taxo tree <ordner>` baut den Stammbaum über `parent:`/`parents:` als ASCII-Baum auf.

## Phase 3: Profile, Check & Komfort
- [x] **T3.1:** `.profile.toml`-Loader mit 5-Stufen-Kaskade und `include_str!`-Default für `.taxo`.
- [x] **T3.2:** `taxo check <ordner> [--strict]` (Pflichtfelder, tote `@`/`&`-Links, Alias-Fallback für Synonyme, Medien-Warnungen, `"unknown"`-Fallback im JSON).
- [x] **T3.3:** Weitere Ausgabeformate für `taxo parse` (`csv`, `tsv`, `md` inkl. Kursiv-Typografie) sowie `taxo new "<Name>"` auf `stdout`.

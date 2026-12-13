# TaxoLang – Tasks

Jeder Task ist ein kleiner, eigenständig testbarer vertikaler Schnitt. Der nächste Task startet erst, wenn der aktuelle sauber getestet ist.

## v0.1 – Kern & schreibfreie Referenz-CLI (abgeschlossen)

### Phase 0: Fundament (ohne Code)
- [x] **T0.1:** Repository mit `CONSTITUTION.md`, `docs/SPEC.md`, `docs/PLAN.md`, `docs/TASKS.md` anlegen.
- [x] **T0.2:** `profiles/biologie.profile.toml` sowie die zwei Testdateien `examples/Quercus_robur.taxo` und `examples/Haemanthus_albiflos.taxo` committen.

### Phase 1: Erster vertikaler Schnitt (Single-File-Parser)
- [x] **T1.1:** Rust-Projekt anlegen (`cargo init --name taxo`), Dependencies (`clap`, `serde`, `serde_json`, `serde_yaml`) hinzufügen.
- [x] **T1.2:** YAML-Frontmatter vom Fließtext trennen und als generische Map einlesen.
- [x] **T1.3:** Fließtext-Parser für `== Abschnitte ==`, Kommentare (`--`, `[- ... -]`), Notizen (`>`) und die vier Sigils (`@`, `~`, `#`, `&`) inkl. Prozent-Regel (`60-80%%`) und Escaping umsetzen.
- [x] **T1.4:** `taxo parse <datei>` gibt das geparste Dokument als JSON auf `stdout` aus – getestet an beiden `examples/*.taxo`-Dateien.

### Phase 2: Ordner, Medien & Stammbaum
- [x] **T2.1:** Rekursiver Ordner-Scan + Eindeutigkeitsprüfung der Dateinamen.
- [x] **T2.2:** Case-insensitive Medien-Zuordnung (Rechts-nach-links-Parsing) inkl. Vererbungskette für `media:`-Metadaten.
- [x] **T2.3:** `taxo tree <ordner>` baut den Stammbaum über `parent:`/`parents:` als ASCII-Baum auf.

### Phase 3: Profile, Check & Komfort
- [x] **T3.1:** `.profile.toml`-Loader mit 5-Stufen-Kaskade und `include_str!`-Default für `.taxo`.
- [x] **T3.2:** `taxo check <ordner> [--strict]` (Pflichtfelder, tote `@`/`&`-Links, Alias-Fallback für Synonyme, Medien-Warnungen, `"unknown"`-Fallback im JSON).
- [x] **T3.3:** Weitere Ausgabeformate für `taxo parse` (`csv`, `tsv`, `md` inkl. Kursiv-Typografie) sowie `taxo new "<Name>"` auf `stdout`.

---

## v0.2 – Graph-Exporte, Profile-Komfort, Schreib-Helfer & Python-Anbindung

### Phase 4: CLI-Feinschliff & Export-Ausbau
- [x] **T4.1:** `README.md` auf aktuellen Stand bringen (umgesetzte CLI-Befehle, alle vier Profile `biologie`, `warenkunde`, `screen`, `kosmos` sowie Beispiele dokumentieren).
- [x] **T4.2:** `taxo tree <ordner> [--format ascii|json|mermaid] [--profile <pfad>]` – zuerst in `docs/SPEC.md` spezifizieren, dann redundanzfreien Graph-JSON-Export (`roots`, `nodes`, `cycles`), Mermaid-Flowchart-Export (`flowchart TD`) sowie Profil-Auflösung umsetzen und testen.
- [x] **T4.3:** `taxo init <profil>` (`--list`, optional Ausgabe auf `stdout` oder gezielt als `.profile.toml` ohne Überschreiben) für alle eingebetteten Standardprofile (`biologie`, `warenkunde`, `screen`, `kosmos`).

### Phase 5: Schreib-Helfer & Nebenformate
- [ ] **T5.1:** `add-image`-Kernlogik (Dateiname normalisieren, nächste freie Suffix-Nummer ermitteln, YAML-Schnipsel erzeugen) + CLI-Unterbefehl `taxo add-image` (wiederverwendbar per CLI und später `PyO3`).
- [ ] **T5.2:** Nebenformate `.taxo.list` und `.taxo.inv` – zuerst in `docs/SPEC.md` definieren, dann generischen Parser und Tests ergänzen.

### Phase 6: Python-Anbindung (für SchreibmaschinePY & Kochmaschine)
- [ ] **T6.1:** Crate-/Modul-Schnitt prüfen und `PyO3`/`maturin`-Bindings für die Kern-API (`parse`, `tree`, `check`, `add_image`) bereitstellen (inkl. Wheel-Build-Vorbereitung).

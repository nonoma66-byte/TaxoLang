# TaxoLang & Core-Standard – Spezifikation v0.1.1

*Dieses Dokument beschreibt ausschließlich das Verhalten, die Syntax und die Datenstrukturen (Was & Warum) – unabhängig von der verwendeten Programmiersprache.*

## 1. Übergeordneter Core-Standard

### Dateiaufbau & Blöcke
- **Zeichensatz:** UTF-8 (ohne BOM), Zeilenenden LF oder CRLF.
- **Struktur:** Optionaler YAML-Header (eingeschlossen von `---`), gefolgt vom Fließtext-Körper.
- **Abschnitte:** `== Abschnittsname ==` gliedert längere Texte in benannte Abschnitte (vermeidet Kollisionen mit dem `#`-Sigil).
- **Kommentare:** `-- Text` (einzeilig) und `[- ... -]` (mehrzeiliger Blockkommentar) werden beim Parsen ignoriert.
- **Notizen:** `> Text` kennzeichnet hervorgehobene Beobachtungen oder Hinweise und bleibt als strukturiertes Element erhalten.
- **Formatierung (Markdown-Huckepack):** Basis-Formatierungen wie `**fett**` und `*kursiv*` werden als normaler Fließtext unverändert durchgereicht.

### Die vier Inline-Sigils
Ohne geschweifte Klammern `{}` gilt ein Sigil bis zum nächsten Leer- oder Satzzeichen; mit `{}` sind mehrwortige Begriffe erlaubt. Ein Backslash (`\@`, `\#`, `\~`, `\&`) hebt die Sonderbedeutung auf.

| Sigil | Bedeutung | Syntax-Muster | Beispiel |
| :--- | :--- | :--- | :--- |
| **@** | Verweis auf ein Objekt/Taxon | `@Label{ziel_id}` oder `@Wort` | `@Stieleiche{Quercus robur}` |
| **~** | Alias / Synonym / Trivialname | `~Label{typ}` oder `~Wort` | `~Sommereiche{de}`, `~Quercus pedunculata{syn}` |
| **#** | Merkmal / Eigenschaft / Tag | `#Key{wert%einheit}` oder `#Tag` | `#Wuchshöhe{20-40%m}`, `#winterhart` |
| **&** | Gerichtete Beziehung | `&Typ{ziel_id}` | `&Mykorrhiza{Boletus edulis}` |

- **Prozent-Regel:** Bei `#Key{wert%einheit}` wird immer nur am **ersten** `%` getrennt, damit Prozentangaben wie `#Luftfeuchtigkeit{60-80%%}` ohne Escaping funktionieren.

### Ordner, Dateinamen & Medienzuordnung
- **Ordnerstruktur:** Alle Unterordner einer Sammlung werden rekursiv erfasst. Hierarchien entstehen ausschließlich über `parent:`/`parents:` im Header, niemals über Ordnerpfade. Dateinamen müssen projektweit eindeutig sein.
- **Toleranz:** Dateiendungen und Bild-Suffixe werden unabhängig von Groß-/Kleinschreibung abgeglichen (`.JPG` = `.jpg`). Leerzeichen und Bindestriche im Basisnamen werden beim Abgleich wie Unterstriche behandelt.
- **Medien-Konvention:** Bilder liegen im selben Ordner wie ihre zugehörige Textdatei: `<basisname>.<suffix>[.<nummer>].<ext>` (z. B. `Quercus_robur.habitus.jpg` oder `Quercus_robur.blossom.1.jpg`). Punkte im Basisnamen (z. B. `subsp.`) dürfen die Suffix-Erkennung nicht brechen.

### Medien-Metadaten & Vererbung
Bildmetadaten (`author`, `license`, `date`, `source`, `caption`) werden ausschließlich über Konfiguration und YAML-Frontmatter gepflegt. Spezifischere Angaben überschreiben allgemeinere:
1. Standardwerte in der `.profile.toml` (Sammlungsebene)
2. `media.default` im YAML-Frontmatter (Dateiebene)
3. `media.<suffix>` im YAML-Frontmatter (Einzelbild, z. B. `media.blossom.1`)

Fehlen vom Profil geforderte Felder, wird das Bild dennoch eingebunden und eine Warnung ausgegeben. Im `--strict`-Modus führen fehlende Pflichtfelder zu einem Fehler; im Datenexport kann ein konfigurierbarer Platzhalter (z. B. `"unknown"`) eingesetzt werden.

### Profil-Auflösung (5-Stufen-Kaskade)
Das aktive Fachprofil wird in dieser Reihenfolge gesucht:
1. Explizite Angabe beim Aufruf (`--profile`)
2. `.profile.toml` im aktuellen Ordner oder rekursiv in übergeordneten Ordnern
3. Benutzer-Konfigurationsverzeichnis
4. Eingebautes Standardprofil passend zur Dateiendung
5. Reiner Syntax-Modus (Parsing ohne Profil-Validierung, mit Hinweis auf `stderr`)

### Einzeldatei- und Sammlungs-Export (`taxo parse`)
`taxo parse <pfad>` akzeptiert sowohl eine einzelne Datei als auch einen Sammlungsordner (Ausgabe immer schreibfrei auf `stdout`, Hinweise/Warnungen auf `stderr`):
- **Einzeldatei:** Gibt das geparste Dokument (`meta`, `sections`, `media`) als JSON, CSV, TSV oder Markdown aus.
- **Ordner (Sammlung):** Scannt rekursiv alle Dateien passend zur Profil-Endung in deterministischer Pfad-Reihenfolge und erzeugt:
  - **JSON:** Ein Sammlungsobjekt mit optionalem `profile`-Namen und einer Liste `documents`. Jeder Eintrag trägt `id` (Basisname ohne Endung), `normalized_id` (für toleranten Abgleich von `parent:`/`@`/`&`-Verweisen), `path` (relativer Pfad mit `/`) sowie abgeflacht die Dokumentfelder (`meta`, `sections`, `media`). Medienpfade innerhalb von `media` werden ebenfalls relativ zum gescannten Ordner mit `/` normalisiert, sodass das JSON betriebssystemunabhängig (z. B. für GitHub Pages) nutzbar ist.
  - **CSV / TSV:** Eine gemeinsame Tabelle aller Sigil-Knoten mit vorangestellter Spalte `document` (Basisname).
  - **Markdown:** Alle Dokumente nacheinander, jeweils durch `---` getrennt.

### Stammbaum- und Graph-Export (`taxo tree`)
`taxo tree <ordner> [--format ascii|json|mermaid] [--profile <pfad>]` baut die Hierarchie einer Sammlung ausschließlich aus `parent:` und `parents:` auf (Dateiendung wird analog zu `taxo parse` über die 5-Stufen-Profil-Kaskade aufgelöst). Fehlende Eltern werden als virtuelle Knoten (`exists: false`) ergänzt, Zirkelbezüge sicher erkannt und auf `stderr` gemeldet:
- **ASCII (`ascii`, Standard):** Menschenlesbarer Terminal-Baum (`|--`, `` `-- ``). Virtuelle Eltern werden mit `[?]`, erkannte Zyklen mit `[cycle]` markiert. Einträge mit mehreren Eltern erscheinen unter jedem Elternteil.
- **JSON (`json`):** Redundanzfreier, flacher Graph (DAG) als JSON-Objekt mit den Feldern:
  - `roots`: deterministisch nach Anzeigename sortierte Liste der Wurzel-IDs (`normalized_id`).
  - `nodes`: nach `normalized_id` geordnete Map aller Knoten (jeder Knoten genau einmal, auch bei `parents:`-Mehrfach-Eltern) mit `normalized_id`, `display_name`, `exists`, `parents` und `children` (sortierte Kind-IDs).
  - `cycles`: Liste erkannter Zirkelbezüge als Pfade von `normalized_id`s.
- **Mermaid (`mermaid`):** Direkt einbettbares `flowchart TD`-Diagramm mit deterministischen, keyword-sicheren Knoten-IDs (`n_<id>`), eindeutig deklarierten Labels (inkl. `[?]` bei virtuellen Eltern) und gerichteten Kanten (`-->`) von Eltern zu Kindern.

### Standardprofile ausschreiben (`taxo init`)
`taxo init` macht die eingebetteten Standardprofile (`biologie`, `warenkunde`, `screen`, `kosmos`) direkt verfügbar:
- `taxo init --list`: Listet alle eingebetteten Standardprofile mit Kurzbeschreibung auf `stdout` auf.
- `taxo init <profil>`: Gibt das gewählte Profil (case-insensitive) schreibfrei auf `stdout` aus (z. B. zur Weiterleitung per `> .profile.toml`).
- `taxo init <profil> -o <pfad> [--force]`: Schreibt das Profil in die angegebene Zieldatei (zeigt `<pfad>` auf einen bestehenden Ordner, wird `<pfad>/.profile.toml` verwendet). Bestehende Dateien werden ohne `--force` niemals überschrieben.

### Bilder planen und hinzufügen (`taxo add-image`)
`taxo add-image <dokument> <bild> --suffix <suffix> [--copy | --move] [--format text|json] [--profile <pfad>]` unterstützt das konsistente Anlegen von Mediendateien nach der Medien-Konvention `<basisname>.<suffix>[.<nummer>].<ext>`:
- **Suffix-Normalisierung:** Das Suffix wird strikt auf ASCII-Kleinschreibung normalisiert (Umlaute transliteriert, keine Punkte).
- **Automatische Nummerierung:** Im Ordner der Zieldatei werden vorhandene Bilder desselben Basisnamens und Suffixes ermittelt. Existiert noch kein Bild mit diesem Suffix, entfällt die Nummer (`<basis>.<suffix>.<ext>`); existieren bereits Bilder, wird die nächste freie laufende Nummer ab `1` gewählt (`<basis>.<suffix>.1.<ext>`, `2`, …).
- **YAML-Schnipsel:** Erzeugt ein gebrauchsfertiges `media:`-Fragment für das Frontmatter (inkl. optionaler Angaben `--author`, `--license`, `--date`, `--source`, `--caption`).
- **Sicherer Standard:** Ohne `--copy` oder `--move` arbeitet der Befehl schreibfrei (Plan-Modus) und verändert keine Dateien. Bestehende Zieldateien werden niemals überschrieben. Ist ein Profil aktiv und das Suffix nicht in `allowed_suffixes`, wird eine Warnung auf `stderr` ausgegeben (Pragmatismus vor Strenge).
- **Ausgabeformate:** `text` (Standard: YAML-Schnipsel auf `stdout`, Zielpfad/Hinweise auf `stderr`) oder `json` (vollständiger `AddImagePlan` auf `stdout` für Skripte und grafische Apps).

### Nebenformate: Listen (`.taxo.list`) und Inventare (`.taxo.inv`)
Neben einzelnen Stammdateien (`.taxo`) unterstützt der Core-Standard zwei generische, profilunabhängige Nebenformate mit gemeinsamer, schlanker Zeilen-Grammatik:
- **Dateiendungen:** `<basis_ext>.list` (Standard `.taxo.list`) für kuratierte Listen, Checklisten, Exkursionen oder Abläufe sowie `<basis_ext>.inv` (Standard `.taxo.inv`) für konkrete Bestände, Vorräte, Herbarbelege oder Ausleihposten.
- **Aufbau:** Optionales YAML-Frontmatter (`---`), optionale Abschnitte (`== Abschnittsname ==`), Kommentare (`--`, `[- ... -]`), freie Abschnittsnotizen (`> Text`) sowie Posten-Zeilen (`- ...`).
- **Posten-Zeile:**
  ```text
  - [optional: [ ] oder [x]] [optional: [ID]] [optional: <Zahl>x] <Text & Sigils (@ ~ # &)>
    [optional eingerückt: > Notiz zum Posten oder weitere Sigils/Text]
  ```
  - Checkbox (`[ ]` = offen, `[x]`/`[X]` = erledigt/zurückgegeben/geprüft), Inventar-ID (`[INV-001]`) und Stückzahl (`2x`, `0x`, `1.5x` oder `1,5x`) sind jeweils optional und frei kombinierbar.
  - Eingerückte Folgezeilen (mindestens zwei Leerzeichen oder Tab) gehören zum unmittelbar vorangehenden Posten; eingerückte `>`-Zeilen hängen als Notizen direkt am Posten.
  - Alle vier Inline-Sigils (`@`, `~`, `#`, `&`) gelten unverändert innerhalb von Posten und Notizen.
- **CLI-Verhalten:**
  - `taxo parse <datei.taxo.list | datei.taxo.inv>` erkennt das Nebenformat automatisch an der Doppelendung und exportiert nach `json` (`kind: "list" | "inventory"`, `meta`, `sections` mit `items` und `notes`), `csv`, `tsv` oder `md`.
  - `taxo parse <ordner>` scannt weiterhin ausschließlich Stammdateien (`.taxo`), damit Stammdaten und Listen/Inventare sauber getrennt bleiben.
  - `taxo check <ordner>` prüft zusätzlich alle `.taxo.list`- und `.taxo.inv`-Dateien im Ordner auf Syntax, tote `@`/`&`-Verweise (inkl. Synonym-Fallback gegen die Stammdateien) sowie doppelte `[ID]`s innerhalb derselben `.taxo.inv`-Datei.

---

## 2. Fachprofil: TaxoLang Biologie (v0.1.1)

- **Dateiendung:** `.taxo` (geplante Nebenformate ab v0.2: `.taxo.list`, `.taxo.inv`).
- **Namenswechsel-Schutz:** Alle `~`-Einträge (`{syn}`, `{bas}`, Sprachcodes) bilden eine projektweite Alias-Tabelle. Verweise auf historische Synonyme werden weiterhin aufgelöst und beim Prüfen mit einem Hinweis auf den aktuellen Namen versehen.

### Frontmatter-Schema
| Feld | Typ | Pflicht | Beschreibung / Beispiel |
| :--- | :--- | :--- | :--- |
| `rank` | Enum | Ja | `kingdom`, `class`, `family`, `genus`, `species`, `subsp`, `var`, `forma`, `hybrid`, `cultivar` |
| `parent` / `parents` | String / Liste | Nein* | Übergeordnetes Taxon oder Elternliste bei Hybriden (`[Quercus robur, Quercus petraea]`) |
| `taxon` | String | über Gattung | Name für höhere Ränge ohne Gattung (z. B. `Fagaceae`) |
| `genus` | String | ab Gattung | Gattungsname, z. B. `Quercus` |
| `epithet` | String | ab Art | Artepitheton, z. B. `robur` |
| `infra_rank` | Enum | Nein | `subsp.`, `var.`, `f.` |
| `infra_epithet` | String | Nein | Name der Unterart/Varietät |
| `cultivar` | String | Nein | Sortenname ohne Anführungszeichen |
| `hybrid` | Enum | Nein | `none`, `species` (`×` vor Epitheton), `genus` (`×` vor Gattung) |
| `author` | String | Nein | Erstbeschreiber inkl. Klammerautor, z. B. `(L.) Mill.` |
| `year` | String / Int | Nein | Jahr oder unscharfe Angabe (ISO-8601 bevorzugt, z. B. `"um 1890"` erlaubt) |
| `lang` | String | Nein | ISO-639-1 Sprachcode, z. B. `de` |
| `status` | Map | Nein | Gefährdung, z. B. `{ iucn: LC, rl_de: "*" }` |
| `ids` | Map | Nein | Stabile Normdaten (`gbif`, `wikidata`, `ipni`, `zoobank`) |
| `sources` | Liste | Nein | Literatur- und Textquellen |
| `media` | Map | Nein | Bildmetadaten (`default` und/oder `<suffix>`) |

*\*Pflicht für alle Ränge unterhalb von `kingdom`.*

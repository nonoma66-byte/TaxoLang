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

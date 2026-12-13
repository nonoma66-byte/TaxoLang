# TaxoLang
Menschenlesbares, langzeitstabiles Klartext-Format

**Menschenlesbares, langzeitstabiles Klartext-Format (inspiriert von [Cooklang](https://cooklang.org/)) für biologische Taxonomien, Sammlungen und Archive – betrieben von einem generischen, profilbasierten Parser.**

![Status](https://img.shields.io/badge/status-v0.2.0-brightgreen)
![Spec](https://img.shields.io/badge/spec-v0.2.0-blue)
![Core](https://img.shields.io/badge/core-Rust-orange)

---

## 💡 Die Idee

In der Biologie und im Archivwesen gibt es mächtige Standards wie Darwin Core oder EAD – doch sie sind für Datenbanken und Maschinen gebaut, nicht für Menschen. Wer Feldnotizen, Pflanzenbestände, Herbarbelege oder Sammlungen einfach im Texteditor pflegen und per Git versionieren möchte, landet schnell bei unstrukturiertem Freitext.

**TaxoLang** schließt genau diese Lücke:
* **Langzeitarchivierung zuerst:** Reiner UTF-8-Klartext. Jede `.taxo`-Datei bleibt auch in 50 Jahren ohne Spezialsoftware lesbar.
* **Reines Transportmedium:** Kein Layout, kein Satz, kein Software-Lock-in. TaxoLang transportiert strukturierte Informationen – Apps, Export-Skripte oder Publikations-Tools übernehmen die Darstellung.
* **Ein Motor, viele Welten:** Der Kern-Parser kennt nur die allgemeine Grammatik. Das Fachwissen (Pflichtfelder, Bild-Suffixe, Beziehungen) liegt in einfachen `.profile.toml`-Dateien. So lässt sich derselbe Parser neben **TaxoLang** (Biologie) künftig auch für **ArchivLang** (Archiv/Museum) oder **GeoLang** (Geologie) nutzen.

---

## ✨ Ein Beispiel (`Quercus_robur.taxo`)

TaxoLang kombiniert ein strukturiertes **YAML-Frontmatter** (für strenge Systematik, Normdaten und Bildmetadaten) mit **vier schlanken Inline-Sigils** im Fließtext:

```text
---
rank: species
parent: Quercus
genus: Quercus
epithet: robur
author: L.
year: 1753
lang: de
status:
  iucn: LC
  rl_de: "*"
ids:
  gbif: 2878688
media:
  default:
    author: "Max Mustermann"
    license: "CC-BY-SA 4.0"
---

-- Referenzdatensatz nach TaxoLang v0.1.1

== Beschreibung ==
Die @Stieleiche{Quercus robur} – auch ~Sommereiche{de} oder historisch ~Quercus pedunculata{syn} – erreicht eine #Wuchshöhe{20-40%m} und ist **#winterhart**.

== Standort & Ökologie ==
Sie wächst im #Biotop{EUNIS:G1.22} mit den Zeigerwerten #Ellenberg{L7 T6 K3 F5 R7 N6} und blüht im Zeitraum #Blüte{04-05}.
Ökologisch bildet sie eine &Mykorrhiza{Boletus edulis} und dient als &Wirtspflanze{Tortrix viridana}. Häufige &Verwechslung{Quercus petraea} (Traubeneiche).

> Bestimmungshinweis: Eicheln sitzen an deutlich sichtbaren Stielen, Blätter sind fast ungestielt mit geöhrtem Grund.
```

**Die vier Inline-Sigils im Überblick**

| Sigil | Bedeutung | Beispiel |
|---|---|---|
| @ | Verweis auf ein Taxon / Objekt | @Stieleiche{Quercus robur} |
| ~ | Trivialname, Synonym oder Basionym | ~Sommereiche{de}, ~Quercus pedunculata{syn} |
| # | Merkmal, Messwert oder Tag | #Wuchshöhe{20-40%m}, #winterhart |
| & | Gerichtete ökologische Beziehung | &Mykorrhiza{Boletus edulis}, &Verwechslung{...} |

 * Blöcke & Kommentare: == Abschnitt == gliedert längere Texte, -- und [- ... -] dienen als Kommentare, > markiert hervorgehobene Beobachtungen. Basis-Markdown (**fett**, *kursiv*) wird unverändert durchgereicht.
 * Bilder ohne kaputte Pfade: Fotos liegen einfach im selben Ordner wie ihre .taxo-Datei und werden über semantische Suffixe zugeordnet – z. B. Quercus_robur.habitus.jpg oder Quercus_robur.blossom.1.jpg. Urheber, Quellen und Lizenzen stehen transparent im YAML-Header (kein unsicheres EXIF-Auslesen im Kern).
 * Freie Ordnerstruktur: Der Stammbaum entsteht ausschließlich über parent:/parents: – du sortierst deine Ordner so, wie es für deinen Alltag am besten passt.

   
## 🛠️ Architektur & CLI (`taxo`)

TaxoLang folgt dem Spec-Driven-Development-Prinzip und besteht aus einem schlanken, generischen Rust-Kern (später auch via `PyO3` in Python-Apps wie SchreibmaschinePY nutzbar) sowie der schreibfreien Referenz-CLI `taxo`:

* **`taxo parse <pfad> [--format json|csv|tsv|md] [--profile <pfad>]`** – Parst eine Einzeldatei (`.taxo` sowie Nebenformate `.taxo.list` und `.taxo.inv`) oder einen kompletten Sammlungsordner (rekursiv) und gibt das Ergebnis auf `stdout` aus.
* **`taxo check <ordner> [--strict] [--profile <pfad>]`** – Prüft Syntax, Profil-Pflichtfelder, tote `@`/`&`-Verweise (auch aus `.taxo.list` & `.taxo.inv`), Synonyme, Zirkelbezüge, doppelte Inventar-IDs und Bildmetadaten.
* **`taxo tree <ordner> [--format ascii|json|mermaid] [--profile <pfad>]`** – Baut den taxonomischen Stammbaum bzw. Graph über `parent:`/`parents:` als ASCII-Baum, redundanzfreies Graph-JSON oder Mermaid-Flowchart auf.
* **`taxo new "<Name>"`** – Generiert ein sauberes `.taxo`-Grundgerüst auf `stdout` (inkl. vorgeschlagenem Dateinamen auf `stderr`).
* **`taxo init [--list] [<profil>] [-o <pfad>] [--force]`** – Listet alle eingebetteten Standardprofile auf, gibt eines auf `stdout` aus oder schreibt es gezielt als `.profile.toml` (ohne bestehende Dateien stillschweigend zu überschreiben).
* **`taxo add-image <dokument> <bild> -s <suffix> [--copy | --move] [--format text|json]`** – Normalisiert Suffix & Dateinamen, ermittelt die nächste freie Nummer und erzeugt das fertige YAML-Schnipsel (standardmäßig schreibfrei im Plan-Modus).

Standardmäßig arbeiten alle Befehle **schreibfrei** nach Unix-Philosophie (`stdout` für Nutzdaten, `stderr` für Hinweise/Warnungen); `taxo init` schreibt nur mit `-o`/`--output`, `taxo add-image` nur mit `--copy` oder `--move`. Mit `taxo --help` (bzw. `taxo <befehl> --help`) ist jederzeit eine eingebaute Übersicht abrufbar.

---

## 🧩 Fachprofile (`profiles/`)

Der Rust-Kern kennt ausschließlich die neutrale Grundgrammatik. Fachvokabular, Pflichtfelder, erlaubte Beziehungen und Bild-Suffixe liegen vollständig in deklarativen `.profile.toml`-Dateien:

| Profil | Datei | Einsatzbereich |
| :--- | :--- | :--- |
| **Biologie** *(Standard)* | [`profiles/biologie.profile.toml`](profiles/biologie.profile.toml) | Botanik, Mykologie & Zoologie (Taxonomie, Normdaten, ökologische Relationen) |
| **Warenkunde** | [`profiles/warenkunde.profile.toml`](profiles/warenkunde.profile.toml) | Kulinarische Warenkunde (Gewürze, Kräuter, Öle, Salze, Mischungen & Grundzutaten) |
| **Screen** | [`profiles/screen.profile.toml`](profiles/screen.profile.toml) | Lineare und nicht-lineare Präsentationen & Wissensräume (Screenmaschine) |
| **Kosmos** | [`profiles/kosmos.profile.toml`](profiles/kosmos.profile.toml) | Interaktive Projekt- & Evolutionskarten (z. B. für GitHub Pages) |

Profile werden automatisch über eine 5-Stufen-Kaskade aufgelöst (`--profile` → `.profile.toml` im Ordner/Elternordner → Benutzer-Konfig → eingebettetes Standardprofil → Syntax-Modus).

---

## 🐍 Python-Anbindung (`bindings/python/`)

Für grafische Python-Apps (z. B. **SchreibmaschinePY** und **Kochmaschine**) liegen unter [`bindings/python/`](bindings/python/) fertige **PyO3/maturin-Bindings** (`taxolang`, `abi3` für Python ≥ 3.9 inkl. Type-Stubs `taxolang.pyi`). Damit stehen `parse_document`, `parse_file`, `parse_directory`, `parse_list`, `build_tree`, `render_tree_mermaid`, `check_directory`, `plan_add_image`, `execute_add_image`, `builtin_profiles` und `new_template` direkt per `import taxolang` ohne Subprozess-Overhead bereit.

---

## 📦 Releases & Einsatz in GitHub Actions (z. B. GitHub Pages)

Über den Workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) werden automatisch **statisch gelinkte Binaries** ohne externe Laufzeit-Abhängigkeiten gebaut und im GitHub Release bereitgestellt:
 * **Linux (`x86_64-unknown-linux-musl`):** `taxo-x86_64-unknown-linux-musl.tar.gz` (ideal für GitHub Actions / GitHub Pages)
 * **Windows (`x86_64-pc-windows-msvc`):** `taxo-x86_64-pc-windows-msvc.zip`
 * **Prüfsummen:** `SHA256SUMS.txt`

Ein Release wird automatisch beim Push eines Versions-Tags (`v*`, z. B. `git tag v0.2.0 && git push origin v0.2.0`) erzeugt – oder manuell im Tab **Actions → Release → Run workflow** für einen bestehenden Tag angestoßen. *(Idee für später: bei Bedarf `aarch64-unknown-linux-musl` für ARM-Systeme/Raspberry Pi in der Build-Matrix ergänzen.)*

**Einbindung in einem eigenen GitHub-Pages-Workflow (z. B. Projekt-Kosmos):**

```yaml
- name: TaxoLang CLI (statisches Linux-Binary) laden
  run: |
    curl -sSL https://github.com/nonoma66-byte/TaxoLang/releases/download/v0.2.0/taxo-x86_64-unknown-linux-musl.tar.gz \
      | tar -xz
    chmod +x taxo
    sudo mv taxo /usr/local/bin/taxo
    taxo --version
```

## 📚 Dokumentation
 * [`CONSTITUTION.md`](CONSTITUTION.md) – Unverrückbare Grundprinzipien des Projekts
 * [`CHANGELOG.md`](CHANGELOG.md) – Versionshistorie & Release-Notes
 * [`docs/SPEC.md`](docs/SPEC.md) – Vollständige Spezifikation v0.2.0 (Core-Standard, Nebenformate & Biologie-Profil)
 * [`docs/PLAN.md`](docs/PLAN.md) – Technischer Architektur-Plan (Rust-Core, CLI, PyO3)
 * [`docs/TASKS.md`](docs/TASKS.md) – Roadmap & Arbeitspakete (v0.1 & v0.2 abgeschlossen)
 * [`profiles/`](profiles/) – Deklarative `.profile.toml`-Dateien (`biologie`, `warenkunde`, `screen`, `kosmos`)
 * [`bindings/python/`](bindings/python/) – Python-Bindings (`PyO3` / `maturin`) inkl. Type-Stubs und Tests
 * [`examples/`](examples/) – Praxisbeispiele (`Quercus_robur.taxo`, `Haemanthus_albiflos.taxo`, `Garam_Masala.taxo`, `Olivenoel_nativ_extra.taxo`, `TaxoLang_Kern.taxo`)

## 🤝 Mitmachen & Feedback
TaxoLang steht noch ganz am Anfang – und genau jetzt ist der beste Zeitpunkt zum Mitdenken!
Egal ob du Botaniker, Zoologin, Mykologe, Gärtnerin, Archivar oder Rust-/Python-Enthusiast bist:
 * Fehlt dir ein wichtiges Feld, ein Bild-Suffix oder ein biologischer Sonderfall?
 * Hast du Ideen für ein eigenes Profil (z. B. Pilze, Entomologie, Archiv)?
Öffne gern ein Issue oder starte eine Discussion – jede Perspektive aus der Praxis macht das Format robuster!

## 📄 Lizenz
Veröffentlicht unter der MIT-Lizenz


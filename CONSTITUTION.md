# TaxoLang – Constitution

Diese Grundsätze sind das unverrückbare Fundament des Projekts. Jede Spezifikation, Architektur-Entscheidung und Code-Änderung (durch Menschen oder KI-Agenten) muss diesen Prinzipien entsprechen.

1. **Langzeitarchivierung vor Software-Komfort:** Alle Daten liegen in reinem UTF-8-Klartext vor. Eine Datei muss auch in 50 Jahren ohne Spezialsoftware in jedem einfachen Texteditor vollständig lesbar und verständlich sein.
2. **Reines Transportmedium:** TaxoLang transportiert strukturierte Informationen – nicht mehr und nicht weniger. Layout, Satz, Druckausgabe und Bildbearbeitung sind ausdrücklich nicht Aufgabe des Formats oder des Core-Parsers.
3. **Strikte Trennung von Grammatik und Fachwissen:** Der Kern-Parser kennt ausschließlich die allgemeine Syntax (Frontmatter, Blöcke, Sigils, Dateizuordnung). Fachspezifische Regeln (Biologie, Archiv, Geologie) leben ausschließlich in deklarativen `.profile.toml`-Dateien.
4. **Klartext als einzige Wahrheit (Kein EXIF im Kern):** Der Core-Parser liest keine eingebetteten Binär-Metadaten (EXIF/IPTC/XMP) aus Bildern. Bildquellen, Urheber und Lizenzen werden transparent im YAML-Frontmatter gepflegt.
5. **Postel’s Law:** Werkzeuge erzeugen strikte, saubere, betriebssystemfreundliche Dateinamen und Strukturen – der Parser liest handgeschriebene Dateien jedoch maximal tolerant ein (z. B. Groß-/Kleinschreibung, Leerzeichen).
6. **Schreibfreiheit in v0.1:** Die Referenz-CLI (v0.1) verändert niemals bestehende Nutzerdateien. Ergebnisse gehen auf `stdout`, Warnungen und Fehler auf `stderr`.
7. **Pragmatismus vor Strenge:** Fehlende Bildmetadaten oder Stil-Abweichungen brechen den Workflow im Alltag nicht ab, sondern erzeugen Warnungen. Strenge Prüfungen erfolgen explizit über `--strict`.

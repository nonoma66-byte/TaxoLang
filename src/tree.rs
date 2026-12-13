//! Stammbaum-Aufbau über `parent:` / `parents:` und ASCII-Darstellung.
//!
//! Hierarchien entstehen in TaxoLang ausschließlich über die Frontmatter-Felder
//! `parent` (einzelnes Elternteil) und `parents` (mehrere Eltern, z. B. bei
//! Hybriden oder Gewürzmischungen) – niemals über die Ordnerstruktur.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::ParseError;
use crate::frontmatter::{Metadata, extract_frontmatter};
use crate::scanner::{ScanError, normalize_stem, scan_directory};

/// Fehler beim Aufbau eines Stammbaums aus einem Sammlungsordner.
#[derive(Debug)]
pub enum TreeError {
    /// Fehler beim Ordner-Scan oder doppelte Dateinamen.
    Scan(ScanError),
    /// Eine Datei konnte nicht gelesen werden.
    Io { path: PathBuf, source: io::Error },
    /// Ungültiges Frontmatter in einer Datei.
    Parse { path: PathBuf, source: ParseError },
}

impl fmt::Display for TreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scan(err) => write!(f, "{err}"),
            Self::Io { path, source } => {
                write!(
                    f,
                    "Datei '{}' konnte nicht gelesen werden: {source}",
                    path.display()
                )
            }
            Self::Parse { path, source } => {
                write!(
                    f,
                    "Datei '{}' konnte nicht geparst werden: {source}",
                    path.display()
                )
            }
        }
    }
}

impl std::error::Error for TreeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Scan(err) => Some(err),
            Self::Io { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
        }
    }
}

impl From<ScanError> for TreeError {
    fn from(err: ScanError) -> Self {
        Self::Scan(err)
    }
}

/// Einzelner Knoten im Stammbaum (reale Datei oder virtueller Elternknoten).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode {
    /// Normalisierter Schlüssel für den Abgleich (z. B. `"quercus_robur"`).
    pub normalized_id: String,
    /// Menschenlesbarer Anzeigename (z. B. `"Quercus robur"`).
    pub display_name: String,
    /// `true`, wenn eine eigene `.taxo`-Datei existiert; `false` für virtuelle Eltern.
    pub exists: bool,
    /// Normalisierte Schlüssel der direkten Eltern.
    pub parents: Vec<String>,
}

/// Serialisierbarer Knoten im flachen Graph-JSON-Export (`taxo tree --format json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TreeGraphNode {
    /// Normalisierter Schlüssel für den Abgleich (z. B. `"quercus_robur"`).
    pub normalized_id: String,
    /// Menschenlesbarer Anzeigename (z. B. `"Quercus robur"`).
    pub display_name: String,
    /// `true`, wenn eine eigene Datei existiert; `false` für virtuelle Eltern.
    pub exists: bool,
    /// Normalisierte Schlüssel der direkten Eltern.
    pub parents: Vec<String>,
    /// Deterministisch nach Anzeigename sortierte Schlüssel der direkten Kinder.
    pub children: Vec<String>,
}

/// Redundanzfreier Graph-Export (DAG) eines [`TaxoTree`] für JSON-Ausgabe und Apps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TreeGraphExport {
    /// Wurzelknoten ohne Eltern, sortiert nach Anzeigename.
    pub roots: Vec<String>,
    /// Alle Knoten eindeutig nach `normalized_id` indiziert (keine Duplikate bei `parents:`).
    pub nodes: BTreeMap<String, TreeGraphNode>,
    /// Liste erkannter Zirkelbezüge als Pfade von `normalized_id`s.
    pub cycles: Vec<Vec<String>>,
}

/// Aufgebauter Stammbaum (DAG mit Zyklus-Schutz) einer Sammlung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaxoTree {
    /// Alle bekannten Knoten (reale Dateien + virtuelle Elternknoten).
    pub nodes: BTreeMap<String, TreeNode>,
    /// Zuordnung `parent_id -> sortierte Liste von child_ids`.
    pub children: BTreeMap<String, Vec<String>>,
    /// Wurzelknoten ohne Eltern, sortiert nach Anzeigename.
    pub roots: Vec<String>,
}

impl TaxoTree {
    /// Scannt einen Ordner rekursiv, liest alle Frontmatter ein und baut den Stammbaum auf.
    pub fn from_directory(root: &Path, extension: &str) -> Result<Self, TreeError> {
        let scan = scan_directory(root, extension)?;
        scan.ensure_unique()?;

        let mut raw_entries = Vec::with_capacity(scan.files.len());

        for file in scan.files {
            let content = fs::read_to_string(&file.path).map_err(|source| TreeError::Io {
                path: file.path.clone(),
                source,
            })?;
            let (meta, _body) =
                extract_frontmatter(&content).map_err(|source| TreeError::Parse {
                    path: file.path.clone(),
                    source,
                })?;

            let parent_names = extract_parents(&meta);
            let display_name = file.stem.replace('_', " ");

            raw_entries.push((file.normalized_name, display_name, parent_names));
        }

        Ok(Self::from_raw_entries(raw_entries))
    }

    /// Baut einen [`TaxoTree`] aus Tupeln `(normalized_id, display_name, raw_parent_names)`.
    pub fn from_raw_entries(entries: Vec<(String, String, Vec<String>)>) -> Self {
        let mut nodes: BTreeMap<String, TreeNode> = BTreeMap::new();

        // 1. Alle real existierenden Dateien als Knoten registrieren.
        for (normalized_id, display_name, raw_parents) in &entries {
            let parent_ids: Vec<String> = raw_parents.iter().map(|p| normalize_stem(p)).collect();

            nodes.insert(
                normalized_id.clone(),
                TreeNode {
                    normalized_id: normalized_id.clone(),
                    display_name: display_name.clone(),
                    exists: true,
                    parents: parent_ids,
                },
            );
        }

        // 2. Fehlende Eltern als virtuelle Wurzelknoten ergänzen und Kind-Listen füllen.
        let mut children_sets: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

        for (child_id, _, raw_parents) in entries {
            for raw_parent in raw_parents {
                let parent_id = normalize_stem(&raw_parent);
                if parent_id.is_empty() {
                    continue;
                }

                nodes.entry(parent_id.clone()).or_insert_with(|| TreeNode {
                    normalized_id: parent_id.clone(),
                    display_name: raw_parent.replace('_', " "),
                    exists: false,
                    parents: Vec::new(),
                });

                children_sets
                    .entry(parent_id)
                    .or_default()
                    .insert(child_id.clone());
            }
        }

        // 3. Kind-Listen und Wurzelknoten deterministisch nach Anzeigename sortieren.
        let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (parent_id, child_set) in children_sets {
            let mut list: Vec<String> = child_set.into_iter().collect();
            sort_ids_by_display_name(&mut list, &nodes);
            children.insert(parent_id, list);
        }

        let mut roots: Vec<String> = nodes
            .values()
            .filter(|node| node.parents.is_empty())
            .map(|node| node.normalized_id.clone())
            .collect();
        sort_ids_by_display_name(&mut roots, &nodes);

        Self {
            nodes,
            children,
            roots,
        }
    }

    /// Prüft, ob der Baum mindestens einen Zirkelbezug enthält.
    pub fn find_cycles(&self) -> Vec<Vec<String>> {
        let mut cycles = Vec::new();
        let mut visited_globally = BTreeSet::new();

        for id in self.nodes.keys() {
            if visited_globally.contains(id) {
                continue;
            }
            let mut stack = Vec::new();
            self.dfs_cycles(id, &mut stack, &mut visited_globally, &mut cycles);
        }

        cycles
    }

    fn dfs_cycles(
        &self,
        current: &str,
        stack: &mut Vec<String>,
        visited_globally: &mut BTreeSet<String>,
        cycles: &mut Vec<Vec<String>>,
    ) {
        if let Some(pos) = stack.iter().position(|id| id == current) {
            let mut cycle = stack[pos..].to_vec();
            cycle.push(current.to_string());
            cycles.push(cycle);
            return;
        }

        if !visited_globally.insert(current.to_string()) {
            return;
        }

        stack.push(current.to_string());
        if let Some(kids) = self.children.get(current) {
            for kid in kids {
                self.dfs_cycles(kid, stack, visited_globally, cycles);
            }
        }
        stack.pop();
    }

    /// Rendert den Stammbaum als reinen ASCII-Baum (`|--`, `` `-- ``, `|`).
    ///
    /// Virtuelle Elternknoten (ohne eigene `.taxo`-Datei) werden mit `[?]` markiert,
    /// erkannte Zirkelbezüge sicher abgebrochen und mit `[cycle]` gekennzeichnet.
    pub fn render_ascii(&self) -> String {
        let mut lines = Vec::new();
        let mut rendered = BTreeSet::new();

        for (idx, root_id) in self.roots.iter().enumerate() {
            if idx > 0 {
                lines.push(String::new());
            }
            let mut ancestors = Vec::new();
            self.render_root(root_id, &mut ancestors, &mut rendered, &mut lines);
        }

        // Falls isolierte Zyklen ohne Wurzel existieren (z. B. A -> B -> A),
        // trotzdem deterministisch ausgeben, damit nichts unbemerkt verschwindet.
        let mut remaining: Vec<String> = self
            .nodes
            .keys()
            .filter(|id| !rendered.contains(*id))
            .cloned()
            .collect();
        sort_ids_by_display_name(&mut remaining, &self.nodes);

        for id in remaining {
            if rendered.contains(&id) {
                continue;
            }
            if !lines.is_empty() {
                lines.push(String::new());
            }
            let mut ancestors = Vec::new();
            self.render_root(&id, &mut ancestors, &mut rendered, &mut lines);
        }

        lines.join("\n")
    }

    /// Wandelt den Stammbaum in einen redundanzfreien, flachen Graph-Export um.
    ///
    /// Jeder Knoten taucht genau einmal unter seiner `normalized_id` auf – auch bei
    /// Mehrfach-Eltern (`parents:`).
    pub fn to_graph_export(&self) -> TreeGraphExport {
        let mut nodes = BTreeMap::new();

        for (id, node) in &self.nodes {
            let children = self.children.get(id).cloned().unwrap_or_default();
            nodes.insert(
                id.clone(),
                TreeGraphNode {
                    normalized_id: node.normalized_id.clone(),
                    display_name: node.display_name.clone(),
                    exists: node.exists,
                    parents: node.parents.clone(),
                    children,
                },
            );
        }

        TreeGraphExport {
            roots: self.roots.clone(),
            nodes,
            cycles: self.find_cycles(),
        }
    }

    /// Serialisiert den Stammbaum als hübsch formatiertes, redundanzfreies Graph-JSON.
    pub fn render_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&self.to_graph_export())
    }

    /// Rendert den Stammbaum als Mermaid-Flussdiagramm (`flowchart TD`).
    ///
    /// Jeder Knoten wird genau einmal mit einer keyword-sicheren ID (`n_<id>`) deklariert;
    /// virtuelle Eltern erhalten wie in ASCII die Kennzeichnung `[?]`.
    pub fn render_mermaid(&self) -> String {
        let mut lines = vec!["flowchart TD".to_string()];
        if self.nodes.is_empty() {
            return lines.join("\n");
        }

        let mut ordered_ids: Vec<String> = self.nodes.keys().cloned().collect();
        sort_ids_by_display_name(&mut ordered_ids, &self.nodes);

        let mermaid_ids = build_mermaid_ids(&ordered_ids);

        for id in &ordered_ids {
            let mermaid_id = &mermaid_ids[id];
            let label = escape_mermaid_label(&self.format_node_label(id));
            lines.push(format!("    {mermaid_id}[\"{label}\"]"));
        }

        let mut edge_lines = Vec::new();
        for parent_id in &ordered_ids {
            if let Some(kids) = self.children.get(parent_id) {
                let from = &mermaid_ids[parent_id];
                for child_id in kids {
                    if let Some(to) = mermaid_ids.get(child_id) {
                        edge_lines.push(format!("    {from} --> {to}"));
                    }
                }
            }
        }

        if !edge_lines.is_empty() {
            lines.push(String::new());
            lines.extend(edge_lines);
        }

        lines.join("\n")
    }

    fn render_root(
        &self,
        node_id: &str,
        ancestors: &mut Vec<String>,
        rendered: &mut BTreeSet<String>,
        lines: &mut Vec<String>,
    ) {
        lines.push(self.format_node_label(node_id));
        rendered.insert(node_id.to_string());
        ancestors.push(node_id.to_string());

        if let Some(kids) = self.children.get(node_id) {
            for (idx, child_id) in kids.iter().enumerate() {
                let is_last = idx + 1 == kids.len();
                self.render_child(child_id, "", is_last, ancestors, rendered, lines);
            }
        }

        ancestors.pop();
    }

    fn render_child(
        &self,
        node_id: &str,
        prefix: &str,
        is_last: bool,
        ancestors: &mut Vec<String>,
        rendered: &mut BTreeSet<String>,
        lines: &mut Vec<String>,
    ) {
        let connector = if is_last { "`-- " } else { "|-- " };
        let label = self.format_node_label(node_id);

        if ancestors.iter().any(|a| a == node_id) {
            lines.push(format!("{prefix}{connector}{label} [cycle]"));
            return;
        }

        lines.push(format!("{prefix}{connector}{label}"));
        rendered.insert(node_id.to_string());
        ancestors.push(node_id.to_string());

        if let Some(kids) = self.children.get(node_id) {
            let child_prefix = if is_last {
                format!("{prefix}    ")
            } else {
                format!("{prefix}|   ")
            };

            for (idx, child_id) in kids.iter().enumerate() {
                let child_is_last = idx + 1 == kids.len();
                self.render_child(
                    child_id,
                    &child_prefix,
                    child_is_last,
                    ancestors,
                    rendered,
                    lines,
                );
            }
        }

        ancestors.pop();
    }

    fn format_node_label(&self, node_id: &str) -> String {
        match self.nodes.get(node_id) {
            Some(node) if node.exists => node.display_name.clone(),
            Some(node) => format!("{} [?]", node.display_name),
            None => node_id.to_string(),
        }
    }
}

/// Extrahiert alle Eltern-Referenzen aus `parent:` (String) und `parents:` (Liste)
/// im generischen YAML-Frontmatter ohne Duplikate.
pub fn extract_parents(meta: &Metadata) -> Vec<String> {
    let mut parents = Vec::new();
    let mut seen_normalized = BTreeSet::new();

    if let Some(Value::String(parent)) = meta.get("parent") {
        push_unique_parent(parent, &mut parents, &mut seen_normalized);
    }

    if let Some(Value::Array(items)) = meta.get("parents") {
        for item in items {
            if let Value::String(parent) = item {
                push_unique_parent(parent, &mut parents, &mut seen_normalized);
            }
        }
    }

    parents
}

fn push_unique_parent(raw: &str, parents: &mut Vec<String>, seen: &mut BTreeSet<String>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    let normalized = normalize_stem(trimmed);
    if seen.insert(normalized) {
        parents.push(trimmed.to_string());
    }
}

fn sort_ids_by_display_name(ids: &mut [String], nodes: &BTreeMap<String, TreeNode>) {
    ids.sort_by(|a, b| {
        let name_a = nodes
            .get(a)
            .map(|n| n.display_name.to_lowercase())
            .unwrap_or_else(|| a.clone());
        let name_b = nodes
            .get(b)
            .map(|n| n.display_name.to_lowercase())
            .unwrap_or_else(|| b.clone());
        name_a.cmp(&name_b).then_with(|| a.cmp(b))
    });
}

/// Erzeugt deterministische, eindeutige und keyword-sichere Mermaid-Knoten-IDs (`n_<id>`).
fn build_mermaid_ids(ordered_ids: &[String]) -> BTreeMap<String, String> {
    let mut mapping = BTreeMap::new();
    let mut used = BTreeSet::new();

    for id in ordered_ids {
        let sanitized: String = id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        let base = format!("n_{sanitized}");

        let mut candidate = base.clone();
        let mut suffix = 2usize;
        while !used.insert(candidate.clone()) {
            candidate = format!("{base}_{suffix}");
            suffix += 1;
        }

        mapping.insert(id.clone(), candidate);
    }

    mapping
}

/// Escapet Anführungszeichen und Zeilenumbrüche für Mermaid-Node-Labels (`["..."]`).
fn escape_mermaid_label(label: &str) -> String {
    label.replace('"', "&quot;").replace(['\r', '\n'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_multi_level_hierarchy_as_ascii_tree() {
        let tree = TaxoTree::from_raw_entries(vec![
            ("fagaceae".into(), "Fagaceae".into(), vec![]),
            ("quercus".into(), "Quercus".into(), vec!["Fagaceae".into()]),
            (
                "quercus_robur".into(),
                "Quercus robur".into(),
                vec!["Quercus".into()],
            ),
            (
                "quercus_petraea".into(),
                "Quercus petraea".into(),
                vec!["Quercus".into()],
            ),
        ]);

        let expected = "\
Fagaceae
`-- Quercus
    |-- Quercus petraea
    `-- Quercus robur";

        assert_eq!(tree.render_ascii(), expected);
        assert!(tree.find_cycles().is_empty());
    }

    #[test]
    fn supports_multi_parent_hybrids_and_virtual_parents() {
        let tree = TaxoTree::from_raw_entries(vec![
            (
                "quercus_robur".into(),
                "Quercus robur".into(),
                vec!["Quercus".into()],
            ),
            (
                "quercus_petraea".into(),
                "Quercus petraea".into(),
                vec!["Quercus".into()],
            ),
            (
                "quercus_rosacea".into(),
                "Quercus rosacea".into(),
                vec!["Quercus robur".into(), "Quercus petraea".into()],
            ),
        ]);

        let expected = "\
Quercus [?]
|-- Quercus petraea
|   `-- Quercus rosacea
`-- Quercus robur
    `-- Quercus rosacea";

        assert_eq!(tree.render_ascii(), expected);
    }

    #[test]
    fn detects_and_safely_renders_cycles() {
        let tree = TaxoTree::from_raw_entries(vec![
            ("taxon_a".into(), "Taxon A".into(), vec!["Taxon B".into()]),
            ("taxon_b".into(), "Taxon B".into(), vec!["Taxon A".into()]),
        ]);

        assert!(!tree.find_cycles().is_empty());
        let ascii = tree.render_ascii();
        assert!(ascii.contains("Taxon A"));
        assert!(ascii.contains("Taxon B"));
        assert!(ascii.contains("[cycle]"));
    }

    #[test]
    fn builds_tree_from_real_examples_directory() {
        let examples_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
        let tree = TaxoTree::from_directory(&examples_dir, ".taxo")
            .expect("examples/-Stammbaum sollte baubar sein");

        assert!(tree.find_cycles().is_empty());
        let ascii = tree.render_ascii();
        assert!(ascii.contains("Quercus [?]\n`-- Quercus robur"));
        assert!(ascii.contains("Haemanthus [?]\n`-- Haemanthus albiflos"));
        assert!(ascii.contains("Gewuerzmischungen [?]\n`-- Garam Masala"));
        assert!(ascii.contains("Pflanzenoele [?]\n`-- Olivenoel nativ extra"));
    }

    #[test]
    fn renders_flat_graph_json_without_duplicating_multi_parent_nodes() {
        let tree = TaxoTree::from_raw_entries(vec![
            (
                "quercus_robur".into(),
                "Quercus robur".into(),
                vec!["Quercus".into()],
            ),
            (
                "quercus_petraea".into(),
                "Quercus petraea".into(),
                vec!["Quercus".into()],
            ),
            (
                "quercus_rosacea".into(),
                "Quercus rosacea".into(),
                vec!["Quercus robur".into(), "Quercus petraea".into()],
            ),
        ]);

        let json_str = tree.render_json().expect("Graph-JSON sollte serialisieren");
        let value: Value = serde_json::from_str(&json_str).expect("JSON sollte gültig sein");

        assert_eq!(value["roots"], serde_json::json!(["quercus"]));
        assert_eq!(value["cycles"], serde_json::json!([]));

        let nodes = value["nodes"].as_object().expect("nodes sollte Map sein");
        // Genau 4 eindeutige Knoten (kein Duplikat trotz Mehrfach-Eltern bei quercus_rosacea).
        assert_eq!(nodes.len(), 4);
        assert_eq!(nodes["quercus"]["exists"], false);
        assert_eq!(
            nodes["quercus"]["children"],
            serde_json::json!(["quercus_petraea", "quercus_robur"])
        );
        assert_eq!(nodes["quercus_rosacea"]["exists"], true);
        assert_eq!(
            nodes["quercus_rosacea"]["parents"],
            serde_json::json!(["quercus_robur", "quercus_petraea"])
        );
        assert_eq!(nodes["quercus_rosacea"]["children"], serde_json::json!([]));
    }

    #[test]
    fn includes_cycles_in_graph_json_export() {
        let tree = TaxoTree::from_raw_entries(vec![
            ("taxon_a".into(), "Taxon A".into(), vec!["Taxon B".into()]),
            ("taxon_b".into(), "Taxon B".into(), vec!["Taxon A".into()]),
        ]);

        let export = tree.to_graph_export();
        assert!(export.roots.is_empty());
        assert_eq!(export.nodes.len(), 2);
        assert!(!export.cycles.is_empty());
    }

    #[test]
    fn renders_mermaid_flowchart_with_virtual_parents_and_safe_ids() {
        let tree = TaxoTree::from_raw_entries(vec![
            (
                "end".into(),
                "End \"Knoten\"".into(),
                vec!["Fagaceae".into()],
            ),
            (
                "quercus_subsp._robur".into(),
                "Quercus subsp. robur".into(),
                vec!["Fagaceae".into()],
            ),
        ]);

        let mermaid = tree.render_mermaid();
        let expected = "\
flowchart TD
    n_end[\"End &quot;Knoten&quot;\"]
    n_fagaceae[\"Fagaceae [?]\"]
    n_quercus_subsp__robur[\"Quercus subsp. robur\"]

    n_fagaceae --> n_end
    n_fagaceae --> n_quercus_subsp__robur";

        assert_eq!(mermaid, expected);
    }

    #[test]
    fn renders_empty_mermaid_flowchart_cleanly() {
        let tree = TaxoTree::from_raw_entries(vec![]);
        assert_eq!(tree.render_mermaid(), "flowchart TD");
    }
}

//! PyO3-Python-Bindings für den TaxoLang-Kern (`taxo`).
//!
//! Alle Funktionen geben direkt native Python-Objekte (`dict`, `list`, `str`) zurück,
//! deren Struktur 1:1 den JSON-Ausgaben der `taxo`-CLI entspricht.

use std::fs;
use std::path::{Path, PathBuf};

use pyo3::exceptions::{PyIOError, PyValueError};
use pyo3::prelude::*;
use serde::Serialize;

use taxo::check::check_directory as core_check_directory;
use taxo::export::{
    CollectionDocument, CollectionExport, generate_new_template, normalize_relative_path,
    sanitize_filename,
};
use taxo::list::{ListKind, parse_list_document};
use taxo::media::{
    MediaMetadata, execute_add_image as core_execute_add_image, find_media_for_document,
    plan_add_image as core_plan_add_image,
};
use taxo::profile::{
    Profile, builtin_profiles as core_builtin_profiles, find_builtin_profile, resolve_profile,
};
use taxo::scanner::scan_directory;
use taxo::tree::TaxoTree;

/// Wandelt ein beliebiges `Serialize`-Ergebnis über Pythons C-beschleunigtes `json.loads`
/// in native Python-Datenstrukturen (`dict`, `list`, `str`, `int`, `float`, `bool`, `None`) um.
fn to_py_object<T: Serialize>(py: Python<'_>, value: &T) -> PyResult<Py<PyAny>> {
    let json_str = serde_json::to_string(value).map_err(|err| {
        PyValueError::new_err(format!("JSON-Serialisierung fehlgeschlagen: {err}"))
    })?;
    let json_mod = py.import("json")?;
    let obj = json_mod.call_method1("loads", (json_str,))?;
    Ok(obj.unbind())
}

fn load_document_with_media(
    path: &Path,
    profile_ref: Option<&Profile>,
    relative_media_root: Option<&Path>,
) -> PyResult<taxo::GenericDocument> {
    let content = fs::read_to_string(path).map_err(|err| {
        PyIOError::new_err(format!(
            "Datei '{}' konnte nicht gelesen werden: {err}",
            path.display()
        ))
    })?;

    let mut document = taxo::parse_document(&content).map_err(|err| {
        PyValueError::new_err(format!(
            "Datei '{}' konnte nicht geparst werden: {err}",
            path.display()
        ))
    })?;

    if let Some(stem_str) = path.file_stem().and_then(|s| s.to_str()) {
        let fallback_defaults = MediaMetadata::default();
        let media_defaults = profile_ref.map_or(&fallback_defaults, |p| &p.media.defaults);

        let mut media_items =
            find_media_for_document(path, stem_str, &document.meta, media_defaults).map_err(
                |err| {
                    PyIOError::new_err(format!(
                        "Medien für '{}' konnten nicht ermittelt werden: {err}",
                        path.display()
                    ))
                },
            )?;

        if let Some(prof) = profile_ref
            && prof.media.require_metadata
        {
            for item in &mut media_items {
                let missing = item
                    .metadata
                    .missing_required_fields(&prof.media.required_fields);
                if !missing.is_empty() {
                    item.metadata = item.metadata.with_missing_fallback(
                        &prof.media.required_fields,
                        &prof.media.missing_fallback,
                    );
                }
            }
        }

        if let Some(root) = relative_media_root {
            for item in &mut media_items {
                item.path = PathBuf::from(normalize_relative_path(root, &item.path));
            }
        }

        document.media = media_items;
    }

    Ok(document)
}

fn resolve_tree_from_directory(path: &str, profile: Option<&str>) -> PyResult<TaxoTree> {
    let root = Path::new(path);
    let explicit_profile = profile.map(Path::new);
    let resolved = resolve_profile(explicit_profile, root, ".taxo")
        .map_err(|err| PyValueError::new_err(err.to_string()))?;
    let extension = resolved
        .profile()
        .map_or(".taxo", |p| p.file_extension.as_str());

    TaxoTree::from_directory(root, extension).map_err(|err| PyValueError::new_err(err.to_string()))
}

/// Parst einen TaxoLang-Quelltext (`.taxo`) direkt aus einem String in ein Python-`dict`.
///
/// Ideal für Live-Vorschauen beim Tippen in grafischen Editoren (z. B. SchreibmaschinePY).
#[pyfunction]
fn parse_document(py: Python<'_>, text: &str) -> PyResult<Py<PyAny>> {
    let doc = taxo::parse_document(text).map_err(|err| PyValueError::new_err(err.to_string()))?;
    to_py_object(py, &doc)
}

/// Parst einen `.taxo.list`- oder `.taxo.inv`-Quelltext aus einem String.
///
/// `kind` muss `"list"` (Standard) oder `"inventory"` (bzw. `"inv"`) sein.
#[pyfunction]
#[pyo3(signature = (text, kind="list"))]
fn parse_list(py: Python<'_>, text: &str, kind: &str) -> PyResult<Py<PyAny>> {
    let parsed_kind = match kind.trim().to_ascii_lowercase().as_str() {
        "list" => ListKind::List,
        "inventory" | "inv" => ListKind::Inventory,
        other => {
            return Err(PyValueError::new_err(format!(
                "Ungültige Listen-Art '{other}' (erlaubt: 'list' oder 'inventory')"
            )));
        }
    };
    let doc = parse_list_document(text, parsed_kind)
        .map_err(|err| PyValueError::new_err(err.to_string()))?;
    to_py_object(py, &doc)
}

/// Liest eine einzelne `.taxo`-, `.taxo.list`- oder `.taxo.inv`-Datei ein.
///
/// Bei `.taxo`-Dateien werden zugehörige Medien im selben Ordner automatisch zugeordnet
/// und optionale Profil-Defaults/Fallbacks berücksichtigt.
#[pyfunction]
#[pyo3(signature = (path, profile=None))]
fn parse_file(py: Python<'_>, path: &str, profile: Option<&str>) -> PyResult<Py<PyAny>> {
    let file_path = Path::new(path);
    let explicit_profile = profile.map(Path::new);

    let custom_base_ext = match explicit_profile {
        Some(prof_path) => {
            let prof = Profile::from_file(prof_path)
                .map_err(|err| PyValueError::new_err(err.to_string()))?;
            Some(prof.file_extension)
        }
        None => None,
    };

    let detected_list_kind = custom_base_ext
        .as_deref()
        .and_then(|base| ListKind::from_path_with_base_extension(file_path, base))
        .or_else(|| ListKind::from_path(file_path));

    if let Some(kind) = detected_list_kind {
        let content = fs::read_to_string(file_path).map_err(|err| {
            PyIOError::new_err(format!(
                "Datei '{}' konnte nicht gelesen werden: {err}",
                file_path.display()
            ))
        })?;
        let doc = parse_list_document(&content, kind)
            .map_err(|err| PyValueError::new_err(err.to_string()))?;
        return to_py_object(py, &doc);
    }

    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_else(|| ".taxo".to_string());

    let resolved = resolve_profile(explicit_profile, file_path, &ext)
        .map_err(|err| PyValueError::new_err(err.to_string()))?;
    let document = load_document_with_media(file_path, resolved.profile(), None)?;
    to_py_object(py, &document)
}

/// Scannt einen Sammlungsordner rekursiv und liefert alle Stammdateien inkl.
/// normalisierter IDs, relativer `/`-Pfade und zugeordneter Medien als Python-`dict`.
#[pyfunction]
#[pyo3(signature = (path, profile=None))]
fn parse_directory(py: Python<'_>, path: &str, profile: Option<&str>) -> PyResult<Py<PyAny>> {
    let root = Path::new(path);
    let explicit_profile = profile.map(Path::new);

    let resolved = resolve_profile(explicit_profile, root, ".taxo")
        .map_err(|err| PyValueError::new_err(err.to_string()))?;
    let profile_ref = resolved.profile();
    let extension = profile_ref.map_or(".taxo", |p| p.file_extension.as_str());

    let scan =
        scan_directory(root, extension).map_err(|err| PyValueError::new_err(err.to_string()))?;

    let mut documents = Vec::with_capacity(scan.files.len());
    for file in scan.files {
        let document = load_document_with_media(&file.path, profile_ref, Some(root))?;
        documents.push(CollectionDocument {
            id: file.stem,
            normalized_id: file.normalized_name,
            path: normalize_relative_path(root, &file.path),
            document,
        });
    }

    let collection = CollectionExport {
        profile: profile_ref.map(|p| p.name.clone()),
        documents,
    };

    to_py_object(py, &collection)
}

/// Baut den redundanzfreien Stammbaum-Graph (`roots`, `nodes`, `cycles`) eines Ordners auf.
#[pyfunction]
#[pyo3(signature = (path, profile=None))]
fn build_tree(py: Python<'_>, path: &str, profile: Option<&str>) -> PyResult<Py<PyAny>> {
    let tree = resolve_tree_from_directory(path, profile)?;
    to_py_object(py, &tree.to_graph_export())
}

/// Rendert den Stammbaum eines Sammlungsordners als ASCII-Baum.
#[pyfunction]
#[pyo3(signature = (path, profile=None))]
fn render_tree_ascii(path: &str, profile: Option<&str>) -> PyResult<String> {
    let tree = resolve_tree_from_directory(path, profile)?;
    Ok(tree.render_ascii())
}

/// Rendert den Stammbaum eines Sammlungsordners als Mermaid-Flussdiagramm (`flowchart TD`).
#[pyfunction]
#[pyo3(signature = (path, profile=None))]
fn render_tree_mermaid(path: &str, profile: Option<&str>) -> PyResult<String> {
    let tree = resolve_tree_from_directory(path, profile)?;
    Ok(tree.render_mermaid())
}

/// Validiert einen Sammlungsordner (inkl. `.taxo.list` und `.taxo.inv`) gegen das aktive Profil.
#[pyfunction]
#[pyo3(signature = (path, profile=None))]
fn check_directory(py: Python<'_>, path: &str, profile: Option<&str>) -> PyResult<Py<PyAny>> {
    let root = Path::new(path);
    let explicit_profile = profile.map(Path::new);
    let resolved = resolve_profile(explicit_profile, root, ".taxo")
        .map_err(|err| PyValueError::new_err(err.to_string()))?;

    let report = core_check_directory(root, resolved.profile())
        .map_err(|err| PyValueError::new_err(err.to_string()))?;
    to_py_object(py, &report)
}

/// Plant schreibfrei das Hinzufügen einer Bilddatei zu einem Dokument und liefert
/// Zielpfad, nächste freie Suffix-Nummer und fertiges YAML-Schnipsel zurück.
#[pyfunction]
#[allow(clippy::too_many_arguments)]
#[pyo3(signature = (document_path, source_image, suffix, author=None, license=None, date=None, source=None, caption=None))]
fn plan_add_image(
    py: Python<'_>,
    document_path: &str,
    source_image: &str,
    suffix: &str,
    author: Option<String>,
    license: Option<String>,
    date: Option<String>,
    source: Option<String>,
    caption: Option<String>,
) -> PyResult<Py<PyAny>> {
    let metadata = MediaMetadata {
        author,
        license,
        date,
        source,
        caption,
    };
    let plan = core_plan_add_image(
        Path::new(document_path),
        Path::new(source_image),
        suffix,
        &metadata,
    )
    .map_err(|err| PyValueError::new_err(err.to_string()))?;
    to_py_object(py, &plan)
}

/// Plant und kopiert (oder verschiebt bei `move_file=True`) eine Bilddatei sicher
/// an den Zielpfad ohne bestehende Dateien zu überschreiben.
#[pyfunction]
#[allow(clippy::too_many_arguments)]
#[pyo3(signature = (document_path, source_image, suffix, move_file=false, author=None, license=None, date=None, source=None, caption=None))]
fn execute_add_image(
    py: Python<'_>,
    document_path: &str,
    source_image: &str,
    suffix: &str,
    move_file: bool,
    author: Option<String>,
    license: Option<String>,
    date: Option<String>,
    source: Option<String>,
    caption: Option<String>,
) -> PyResult<Py<PyAny>> {
    let metadata = MediaMetadata {
        author,
        license,
        date,
        source,
        caption,
    };
    let plan = core_plan_add_image(
        Path::new(document_path),
        Path::new(source_image),
        suffix,
        &metadata,
    )
    .map_err(|err| PyValueError::new_err(err.to_string()))?;
    core_execute_add_image(&plan, move_file)
        .map_err(|err| PyValueError::new_err(err.to_string()))?;
    to_py_object(py, &plan)
}

/// Liefert eine Liste aller im Kern eingebetteten Standardprofile (`key`, `description`).
#[pyfunction]
fn builtin_profiles(py: Python<'_>) -> PyResult<Py<PyAny>> {
    #[derive(Serialize)]
    struct ProfileSummary<'a> {
        key: &'a str,
        description: &'a str,
    }

    let list: Vec<ProfileSummary<'_>> = core_builtin_profiles()
        .iter()
        .map(|entry| ProfileSummary {
            key: entry.key,
            description: entry.description,
        })
        .collect();
    to_py_object(py, &list)
}

/// Liefert den vollständigen TOML-Quelltext eines eingebetteten Standardprofils
/// (`biologie`, `warenkunde`, `screen`, `kosmos`).
#[pyfunction]
fn get_builtin_profile(name: &str) -> PyResult<String> {
    find_builtin_profile(name)
        .map(|entry| entry.toml.to_string())
        .ok_or_else(|| PyValueError::new_err(format!("Unbekanntes Standardprofil '{name}'")))
}

/// Erzeugt ein sauberes `.taxo`-Grundgerüst samt vorgeschlagenem Dateinamen.
#[pyfunction]
fn new_template(py: Python<'_>, name: &str) -> PyResult<Py<PyAny>> {
    #[derive(Serialize)]
    struct NewTemplateResult {
        suggested_filename: String,
        content: String,
    }

    let result = NewTemplateResult {
        suggested_filename: sanitize_filename(name, ".taxo"),
        content: generate_new_template(name),
    };
    to_py_object(py, &result)
}

/// Generischer, profilbasierter TaxoLang-Parser für Python (developed by Gemini and an Human).
#[pymodule]
fn taxolang(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_function(wrap_pyfunction!(parse_document, m)?)?;
    m.add_function(wrap_pyfunction!(parse_list, m)?)?;
    m.add_function(wrap_pyfunction!(parse_file, m)?)?;
    m.add_function(wrap_pyfunction!(parse_directory, m)?)?;
    m.add_function(wrap_pyfunction!(build_tree, m)?)?;
    m.add_function(wrap_pyfunction!(render_tree_ascii, m)?)?;
    m.add_function(wrap_pyfunction!(render_tree_mermaid, m)?)?;
    m.add_function(wrap_pyfunction!(check_directory, m)?)?;
    m.add_function(wrap_pyfunction!(plan_add_image, m)?)?;
    m.add_function(wrap_pyfunction!(execute_add_image, m)?)?;
    m.add_function(wrap_pyfunction!(builtin_profiles, m)?)?;
    m.add_function(wrap_pyfunction!(get_builtin_profile, m)?)?;
    m.add_function(wrap_pyfunction!(new_template, m)?)?;
    Ok(())
}

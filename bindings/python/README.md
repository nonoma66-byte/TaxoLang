# TaxoLang Python-Bindings (`taxolang`)

Native Python-Anbindung für den Rust-Kern von **TaxoLang** via `PyO3` und `maturin` – gedacht für Python-Apps wie **SchreibmaschinePY** und **Kochmaschine**.

## Installation & Build (lokal)

Mit `uv` (empfohlen, ohne globale Installation):

```powershell
cd bindings/python
uvx maturin build --release
```

Das erzeugte Wheel (`.whl`) liegt anschließend in `target/wheels/` und lässt sich in jeder Python-Umgebung (ab Python 3.9 dank `abi3`) installieren:

```powershell
pip install target/wheels/taxolang-*.whl
```

Für direkte Entwicklung in einer bestehenden `.venv`:

```powershell
uvx maturin develop
```

## Schnellbeispiel

```python
import taxolang

# Einzeltext direkt beim Tippen parsen (z. B. SchreibmaschinePY)
doc = taxolang.parse_document("---\nrank: species\n---\n== Text ==\n#Wuchshöhe{20-40%m}")

# Ganze Sammlung, Stammbaum-Graph und Validierung
collection = taxolang.parse_directory("examples")
graph = taxolang.build_tree("examples")
mermaid = taxolang.render_tree_mermaid("examples")
report = taxolang.check_directory("examples")

# Bild hinzufügen planen (schreibfrei)
plan = taxolang.plan_add_image(
    "examples/Quercus_robur.taxo",
    "foto.jpg",
    "habitus",
    author="Max Mustermann",
)
print(plan["target_file_name"], plan["yaml_snippet"])
```

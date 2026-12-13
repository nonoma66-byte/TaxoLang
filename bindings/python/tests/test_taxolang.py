"""Integrationstests für die PyO3-Python-Bindings (`taxolang`)."""

from pathlib import Path
import tempfile
import unittest

import taxolang

REPO_ROOT = Path(__file__).resolve().parents[3]
EXAMPLES_DIR = REPO_ROOT / "examples"


class TaxoLangBindingsTest(unittest.TestCase):
    def test_parse_document_from_string(self) -> None:
        doc = taxolang.parse_document(
            "---\nrank: species\n---\n\n== Beschreibung ==\n"
            "Die @Stieleiche{Quercus robur} erreicht #Wuchshöhe{20-40%m} und #Luftfeuchtigkeit{60-80%%}.\n"
        )
        self.assertEqual(doc["meta"]["rank"], "species")
        self.assertEqual(doc["sections"][0]["title"], "Beschreibung")

    def test_parse_directory_and_tree_on_examples(self) -> None:
        collection = taxolang.parse_directory(str(EXAMPLES_DIR))
        ids = {entry["id"] for entry in collection["documents"]}
        self.assertIn("Quercus_robur", ids)
        self.assertIn("Garam_Masala", ids)

        graph = taxolang.build_tree(str(EXAMPLES_DIR))
        self.assertEqual(graph["cycles"], [])
        self.assertIn("quercus_robur", graph["nodes"])
        self.assertGreater(len(graph["nodes"]["garam_masala"]["parents"]), 1)

        ascii_tree = taxolang.render_tree_ascii(str(EXAMPLES_DIR))
        self.assertIn("Quercus robur", ascii_tree)

        mermaid = taxolang.render_tree_mermaid(str(EXAMPLES_DIR))
        self.assertTrue(mermaid.startswith("flowchart TD\n"))
        self.assertIn("n_quercus --> n_quercus_robur", mermaid)

    def test_parse_list_and_check_directory_with_companions(self) -> None:
        parsed_inv = taxolang.parse_list(
            "---\ntitle: Regal\n---\n== Gewürze ==\n- [x] [INV-001] 2x @Garam Masala #Menge{45%g}\n  > Frisch gemahlen\n",
            kind="inventory",
        )
        self.assertEqual(parsed_inv["kind"], "inventory")
        item = parsed_inv["sections"][0]["items"][0]
        self.assertEqual(item["id"], "INV-001")
        self.assertTrue(item["checked"])
        self.assertEqual(item["quantity"], 2)
        self.assertEqual(len(item["notes"]), 1)

        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            (tmp_path / "Quercus_robur.taxo").write_text(
                "---\nrank: species\nparent: Quercus\n---\n== Text ==\n~Quercus pedunculata{syn}\n",
                encoding="utf-8",
            )
            (tmp_path / "Bestand.taxo.inv").write_text(
                "- [INV-001] @Stieleiche{Quercus robur}\n- [inv-001] @Fehlend\n",
                encoding="utf-8",
            )

            report = taxolang.check_directory(str(tmp_path))
            self.assertEqual(report["checked_files"], 2)
            messages = [d["message"] for d in report["diagnostics"]]
            self.assertTrue(any("Doppelte Inventar-ID" in m for m in messages))
            self.assertTrue(any("Toter Verweis" in m for m in messages))

    def test_add_image_plan_and_execute(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            doc = tmp_path / "Quercus_robur.taxo"
            src = tmp_path / "IMG_001.JPG"
            doc.write_text("---\nrank: species\n---\n", encoding="utf-8")
            src.write_bytes(b"fake-image-bytes")

            plan = taxolang.plan_add_image(
                str(doc),
                str(src),
                "Habitus",
                author="Sven",
                license="CC-BY-SA 4.0",
            )
            self.assertEqual(plan["target_file_name"], "Quercus_robur.habitus.jpg")
            self.assertIn('author: "Sven"', plan["yaml_snippet"])
            self.assertFalse((tmp_path / "Quercus_robur.habitus.jpg").exists())

            executed = taxolang.execute_add_image(
                str(doc),
                str(src),
                "Habitus",
                move_file=False,
                author="Sven",
            )
            self.assertTrue(Path(executed["target_path"]).is_file())
            self.assertTrue(src.is_file())

    def test_builtin_profiles_and_new_template(self) -> None:
        profiles = taxolang.builtin_profiles()
        keys = [p["key"] for p in profiles]
        self.assertEqual(keys, ["biologie", "warenkunde", "screen", "kosmos"])

        toml_text = taxolang.get_builtin_profile("warenkunde")
        self.assertIn('name = "warenkunde"', toml_text)

        tpl = taxolang.new_template("Quercus robur")
        self.assertEqual(tpl["suggested_filename"], "Quercus_robur.taxo")
        self.assertIn("genus: Quercus", tpl["content"])


if __name__ == "__main__":
    unittest.main()

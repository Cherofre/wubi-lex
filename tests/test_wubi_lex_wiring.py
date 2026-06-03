from __future__ import annotations

import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


class WubiLexWiringTests(unittest.TestCase):
    def test_dict_window_loads_flypy_manager_tab(self) -> None:
        source = (ROOT / "dlg" / "dict" / "dict.aardio").read_text(encoding="utf-8")

        self.assertIn("navFlypy", source)
        self.assertIn('tbs.loadForm(2,"\\dlg\\dict\\flypy.aardio" )', source)
        self.assertIn("winform.showFlypy", source)

    def test_project_file_embeds_flypy_ui_and_project_module(self) -> None:
        project = (ROOT / "default.aproj").read_text(encoding="utf-8")

        self.assertIn('path="dlg\\dict\\flypy.aardio"', project)
        self.assertIn('path="lib\\wubi\\xhyxProject.aardio"', project)

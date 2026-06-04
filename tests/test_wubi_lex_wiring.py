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

    def test_xhyx_project_does_not_use_multi_argument_builder_append(self) -> None:
        source = (ROOT / "lib" / "wubi" / "xhyxProject.aardio").read_text(encoding="utf-8")

        self.assertNotRegex(source, r"\.append\([^\r\n]*,[^\r\n]*,")

    def test_flypy_table_list_has_right_click_edit_command(self) -> None:
        source = (ROOT / "dlg" / "dict" / "flypy.aardio").read_text(encoding="utf-8")

        self.assertIn("winform.listbox.wndproc", source)
        self.assertIn("0x205/*_WM_RBUTTONUP*/", source)
        self.assertIn("'编辑码表'", source)
        self.assertIn("winform.editTable.setFocus()", source)

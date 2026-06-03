from __future__ import annotations

import codecs
import json
import tempfile
import unittest
from pathlib import Path

from tools.flypy_contract import export_tables, import_directory, to_wubi_text


class FlypyContractTests(unittest.TestCase):
    def test_round_trip_preserves_bom_headers_suffixes_and_order(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            table = root / "首选字词.txt"
            table.write_text(
                "---config@码表分类=主码-用户码表\n"
                "---config@码表别名=首选字词\n"
                "有没有\tymyz\n"
                "一模一样\tymyy#固\n"
                "删掉词\tabcd#删#固\n",
                encoding="utf-8-sig",
            )

            project = import_directory(root)
            out = root / "out"
            paths = export_tables(project, out)
            data = paths[0].read_bytes()

        text = data.decode("utf-8-sig")
        self.assertTrue(data.startswith(codecs.BOM_UTF8))
        self.assertIn("---config@码表分类=主码-用户码表", text)
        self.assertIn("---config@码表别名=首选字词", text)
        self.assertLess(text.index("有没有\tymyz"), text.index("一模一样\tymyy#固"))
        self.assertIn("删掉词\tabcd#删#固", text)

    def test_to_wubi_text_generates_short_code_anchor_before_full_codes(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "首选字词.txt").write_text(
                "---config@码表分类=主码-用户码表\n"
                "---config@码表别名=首选字词\n"
                "有没有\tymyz\n"
                "一模一样\tymyy\n"
                "哈哈哈\thhha\n"
                "恍恍惚惚\thhhh\n",
                encoding="utf-8-sig",
            )

            project = import_directory(root)
            rows = to_wubi_text(project).splitlines()

        self.assertEqual(
            rows,
            [
                "ymy\t有没有",
                "ymyz\t有没有\t0",
                "ymyy\t一模一样\t1",
                "hhh\t哈哈哈",
                "hhha\t哈哈哈\t0",
                "hhhh\t恍恍惚惚\t1",
            ],
        )

    def test_import_directory_honors_manager_order_before_unranked_tables(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            for name in ["a.txt", "b.txt", "c.txt"]:
                (root / name).write_text(
                    f"---config@码表分类=主码\n"
                    f"---config@码表别名={name}\n"
                    f"{name}\tabcd\n",
                    encoding="utf-8-sig",
                )
            (root / ".flypy-manager.json").write_text(
                json.dumps({"tableOrder": ["b.txt"]}, ensure_ascii=False),
                encoding="utf-8",
            )

            project = import_directory(root)

        self.assertEqual([table.relative_path for table in project.tables], ["b.txt", "a.txt", "c.txt"])

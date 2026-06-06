from __future__ import annotations

import codecs
import json
import tempfile
import unittest
from pathlib import Path

from tools.flypy_contract import (
    export_tables,
    import_directory,
    make_entry_preferred,
    merge_user_table,
    parse_table_text,
    project_from_wubi_text,
    query_records,
    to_wubi_text,
)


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

    def test_make_entry_preferred_changes_short_code_anchor_order(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "首选字词.txt").write_text(
                "---config@码表分类=主码-用户码表\n"
                "---config@码表别名=首选字词\n"
                "有没有\tymyz\n"
                "一模一样\tymyy\n",
                encoding="utf-8-sig",
            )

            project = import_directory(root)
            moved_index = make_entry_preferred(project, 1, 2)
            rows = to_wubi_text(project).splitlines()

        self.assertEqual(moved_index, 1)
        self.assertEqual(
            rows,
            [
                "ymy\t一模一样",
                "ymyy\t一模一样\t0",
                "ymyz\t有没有\t1",
            ],
        )

    def test_merge_user_table_deletes_adds_and_moves_fixed_entries_to_front(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "首选字词.txt").write_text(
                "---config@码表分类=主码-用户码表\n"
                "---config@码表别名=首选字词\n"
                "阿伯\taabo\n"
                "有没有\tymyz\n"
                "一模一样\tymyy\n",
                encoding="utf-8-sig",
            )

            project = import_directory(root)
            user_table = parse_table_text(
                "---config@码表分类=主码-用户码表\n"
                "---config@码表别名=用户\n"
                "阿伯\taabo#删\n"
                "穆孟飞\tomz\n"
                "一模一样\tymyy#固\n",
                "用户.txt",
            )
            stats = merge_user_table(project, user_table)
            rows = to_wubi_text(project).splitlines()

        self.assertEqual(stats["deleted"], 1)
        self.assertEqual(stats["added"], 2)
        self.assertEqual(stats["fixed"], 1)
        self.assertNotIn("aabo\t阿伯", rows)
        self.assertIn("omz\t穆孟飞", rows)
        self.assertLess(rows.index("ymy\t一模一样"), rows.index("ymyz\t有没有\t1"))
        self.assertLess(rows.index("ymyy\t一模一样\t0"), rows.index("ymyz\t有没有\t1"))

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

    def test_project_from_wubi_text_converts_code_first_rows_to_editable_table(self) -> None:
        project = project_from_wubi_text(
            "小鹤音形( 小词库 )",
            "C:/lex/小鹤音形( 小词库 ).lex",
            "ymy\t有没有\t18697\r\n"
            "ymyz\t有没有\t18697\r\n"
            "ymyy\t一模一样\t25475\r\n"
            "hhh\t哈哈哈\t24734\r\n",
        )

        self.assertEqual(len(project.tables), 1)
        table = project.tables[0]
        self.assertEqual(table.alias, "小鹤音形( 小词库 )")
        self.assertEqual(table.category, "微软五笔导入")
        self.assertEqual(table.relative_path, "C:/lex/小鹤音形( 小词库 ).lex")
        self.assertEqual([(entry.word, entry.code) for entry in table.entries], [
            ("有没有", "ymy"),
            ("有没有", "ymyz"),
            ("一模一样", "ymyy"),
            ("哈哈哈", "hhh"),
        ])

    def test_project_from_wubi_text_still_generates_short_code_anchors(self) -> None:
        project = project_from_wubi_text(
            "小鹤音形",
            "C:/lex/xhyx.lex",
            "ymyz\t有没有\t18697\r\n"
            "ymyy\t一模一样\t25475\r\n",
        )

        self.assertEqual(
            to_wubi_text(project).splitlines(),
            [
                "ymy\t有没有",
                "ymyz\t有没有\t0",
                "ymyy\t一模一样\t1",
            ],
        )

    def test_query_records_matches_desktop_filter_semantics(self) -> None:
        project = project_from_wubi_text(
            "mb",
            "C:/lex/mb.lex",
            "ymyz\t有没有\r\n"
            "ymyy\t一模一样\r\n"
            "dupq\t重复一\r\n"
            "dupq\t重复二\r\n"
            "abc\t候选A\r\n"
            "abcd\t候选B\r\n"
            "fixd\t固顶词\r\n"
            "deld\t删除词\r\n",
        )
        entries = project.tables[0].entries
        entries[6].fixed = True
        entries[7].deleted = True

        self.assertEqual([item.entry.word for item in query_records(project, code="ym")], ["有没有", "一模一样"])
        self.assertEqual([item.entry.word for item in query_records(project, word="模")], [])
        self.assertEqual([item.entry.word for item in query_records(project, word="模", fuzzy=True)], ["一模一样"])
        self.assertEqual([item.entry.word for item in query_records(project, category="mb")][:2], ["有没有", "一模一样"])
        self.assertEqual([item.entry.word for item in query_records(project, fixed_only=True)], ["固顶词"])
        self.assertEqual([item.entry.word for item in query_records(project, deleted_only=True)], ["删除词"])
        self.assertEqual(
            [item.entry.code for item in query_records(project, duplicate_mode="exact")],
            ["dupq", "dupq"],
        )
        self.assertEqual(
            [item.entry.code for item in query_records(project, duplicate_mode="prefix_3_4")],
            ["abc", "abcd"],
        )

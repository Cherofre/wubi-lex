from __future__ import annotations

import unittest
from pathlib import Path

from tools.lex_probe import parse_lex


SAMPLE_LEX = Path(__file__).resolve().parents[1] / 'rust/resource-cache/lex/xhyx.lex'


@unittest.skipUnless(SAMPLE_LEX.exists(), "local WubiLex xhyx sample lex is not available")
class LexProbeTests(unittest.TestCase):
    def test_sample_lex_contains_expected_short_code_anchors(self) -> None:
        records = parse_lex(SAMPLE_LEX)
        rows = [(record.code, record.word, record.weight) for record in records]

        self.assertIn(("ymy", "有没有", 18697), rows)
        self.assertIn(("ymyz", "有没有", 18697), rows)
        self.assertIn(("ymyy", "一模一样", 25475), rows)
        self.assertLess(rows.index(("ymy", "有没有", 18697)), rows.index(("ymyy", "一模一样", 25475)))

        self.assertIn(("hhh", "哈哈哈", 24734), rows)
        self.assertIn(("hhha", "哈哈哈", 24734), rows)
        self.assertIn(("hhhh", "恍恍惚惚", 32585), rows)
        self.assertLess(rows.index(("hhh", "哈哈哈", 24734)), rows.index(("hhhh", "恍恍惚惚", 32585)))


if __name__ == "__main__":
    unittest.main()

import unittest

import eval_focus as focus


def item(content="", start=10, end=13, path="src/a"):
    return {
        "chunk": {
            "file_path": path,
            "start_line": start,
            "end_line": end,
            "content": content,
        }
    }


def text(*sections):
    out = 'Search results for: "q"\n\n'
    for rank, (span, body) in enumerate(sections, 1):
        out += f"## {rank}. src/a:{span}  [score=0.500]\n{body}\n\n"
    return out


TARGET = {"path": "src/a", "declaration": 10, "required": [11, 12]}


class FocusTests(unittest.TestCase):
    def test_match_lines_and_partial_evidence(self):
        hits = [item()]
        shown = focus.parse(text(("10-13", "  L10: def f():\n  L11: x\r")), hits)
        self.assertEqual(shown, [{10, 11}])
        self.assertEqual(
            focus.score(hits, shown, [TARGET]),
            {"shown": 1, "total": 2, "complete": False, "declaration": True},
        )
        self.assertIsNone(focus.score(hits, shown, [dict(TARGET, path="src/b")]))
        self.assertFalse(focus.score(hits, [{11, 12}], [TARGET])["declaration"])

    def test_full_body_with_fences_and_headers(self):
        for body in ("a\nb", "```\n\n## 2. src/a:20-20  [score=1.000]\n  L1: x\n```"):
            hits = [item(f"\n{body}\n"), item(start=20, end=20)]
            out = text(("10-13", f"```\n{body}\n```"), ("20-20", "  L20: y"))
            shown = focus.parse(out, hits)
            self.assertEqual(shown, [{10, 11, 12, 13}, {20}])
            self.assertTrue(focus.score(hits, shown, [TARGET])["complete"])

    def test_mismatch(self):
        good = text(("10-13", "  L10: x"))
        for out, hits in (
            (good, [item(end=14)]),
            (good, [item(), item()]),
            (good, []),
            (text(("10-13", "  L10: x"), ("10-13", "  L10: x")), [item()]),
            (text(("10-13", "  L99: x")), [item()]),
            (text(("10-13", "```\nother\n```")), [item("x")]),
        ):
            with self.assertRaises(ValueError):
                focus.parse(out, hits)

    def test_report(self):
        def variant(numbers, size):
            return {"hits": [item()], "shown": [numbers], "bytes": size}

        rows = [
            {
                "id": 1,
                "category": "nl",
                "baseline": variant({11}, 5),
                "candidate": variant({11, 12}, 7),
            }
        ]
        out, differ = focus.report(rows, {1: [TARGET]})
        self.assertIn("completeness wins: [1]", out)
        self.assertIn("lines shown losses: []", out)
        self.assertIn("median 7 p95 7 max 7", out)
        self.assertEqual(differ, [])


if __name__ == "__main__":
    unittest.main()

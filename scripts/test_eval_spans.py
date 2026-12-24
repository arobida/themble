import json
import unittest

import eval_spans as spans


def chunk(start, end, path="src/a"):
    return {"path": path, "start_line": start, "end_line": end}


TARGET = {
    "symbol": "A.method",
    "path": "src/a",
    "declaration": 10,
    "required": [12, 17],
}


class SpanTests(unittest.TestCase):
    def test_one_chunk_must_contain_all_evidence(self):
        chunks = [chunk(1, 20, "tests/a"), chunk(10, 12), chunk(13, 17)]
        result = spans.score(chunks, [TARGET])
        self.assertEqual(result["declaration_rank"], 2)
        self.assertIsNone(result["implementation_rank"])
        self.assertEqual(
            spans.score(chunks + [chunk(12, 17)], [TARGET])["implementation_rank"], 4
        )

    def test_alternative_and_review(self):
        targets = [TARGET, dict(TARGET, path="src/b")]
        result = spans.score([chunk(12, 112, "src/b")], targets)
        self.assertIsNone(result["declaration_rank"])
        self.assertEqual(result["implementation_rank"], 1)
        self.assertEqual(result["oversized"][0]["path"], "src/b")
        self.assertIsNone(
            spans.score([chunk(1, 2)] * 10 + [chunk(1, 20)], targets)[
                "implementation_rank"
            ]
        )

    def test_paired_counts(self):
        labels = {
            "sha": {
                "1": {"repo": "r", "targets": [TARGET]},
                "2": {"repo": "r", "file_only": True, "targets": []},
            }
        }
        metadata = {"repos": {"r": "sha"}, "options": {"warm_passes": 1}}
        row = {
            "variant": "baseline",
            "phase": "warm",
            "pass_index": 1,
            "repo": "r",
            "id": 1,
            "chunks": [],
        }
        rows = [
            row,
            dict(row, variant="candidate", chunks=[chunk(12, 17)]),
            dict(row, phase="cold"),
        ]
        a, b = spans.report(metadata, rows, labels)
        self.assertEqual(a["n"], 1)
        self.assertEqual(a["hits"]["implementation_rank"]["R@10"], 0)
        self.assertEqual(b["hits"]["implementation_rank"]["R@1"], 1)
        for bad in ([row], rows + [row]):
            with self.assertRaises(ValueError):
                spans.report(metadata, bad, labels)
        metadata["repos"]["r"] = "other"
        with self.assertRaises(ValueError):
            spans.report(metadata, rows, labels)

    def test_dev_manifest(self):
        data = json.loads((spans.DOCS / "eval_external.json").read_text())
        queries = {str(q["id"]): q for q in data["queries"]}
        ids = set()
        labels = spans.load_labels()
        self.assertEqual(
            set(labels),
            {r["rev"] for r in data["repos"].values() if r["split"] == "dev"},
        )
        for sha, entries in labels.items():
            for key, label in entries.items():
                self.assertEqual(label["repo"], queries[key]["repo"])
                self.assertEqual(data["repos"][label["repo"]]["rev"], sha)
                if label.get("file_only"):
                    self.assertFalse(label["targets"])
                    continue
                ids.add(key)
                self.assertTrue(
                    set(queries[key]["answer_files"])
                    & {t["path"] for t in label["targets"]}
                )
                for target in label["targets"]:
                    self.assertTrue(target["symbol"] and target["required"])
                    self.assertGreaterEqual(
                        min(target["required"]), target["declaration"]
                    )
        self.assertIn("173", ids)
        self.assertGreaterEqual(len(ids), 12)

import json
import os
import subprocess
import sys
import tempfile
import unittest
from argparse import Namespace
from pathlib import Path

import search_ab as ab


def chunk(path):
    return {"chunk": {"file_path": path, "start_line": 1, "end_line": 2}, "score": 0.5}


class SearchAB(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.out = Path(tmp.name)

    def test_failures_are_not_misses(self):
        log = self.out / "stderr"

        def cli(code, timeout=5):
            return ab.invoke(
                [
                    sys.executable,
                    "-c",
                    "import sys,time;print('diagnostic',file=sys.stderr,flush=True);"
                    + code,
                ],
                os.environ,
                timeout,
                log,
                10,
            )[0]

        self.assertEqual(cli("print('[]')"), [])
        for code, error in [
            ("print('[]');sys.exit(1)", subprocess.CalledProcessError),
            ("time.sleep(10)", subprocess.TimeoutExpired),
            ("pass", ValueError),
            ("print('garbage')", ValueError),
            ("print('{}')", ValueError),
            ("print('[{}]')", KeyError),
        ]:
            with self.subTest(code=code), self.assertRaises(error):
                cli(code, 0.5 if "sleep" in code else 5)
            self.assertIn("diagnostic", log.read_text())

    def test_invalid_ids_before_checkout(self):
        path = self.out / "docs/eval_external.json"
        path.parent.mkdir()
        for first in [{}, {"id": 102}, {"id": 999}]:
            queries = [first] + [{"id": i} for i in range(102, 221)]
            path.write_text(json.dumps({"queries": queries}))
            with self.assertRaisesRegex(ValueError, "query IDs"):
                ab.evalset.paired_set(self.out, self.out, "dev", self.out)

    def test_bad_fields(self):
        for field, value in [
            ("start_line", True),
            ("end_line", 0),
            ("file_path", ""),
            ("score", float("nan")),
        ]:
            row = chunk("a")
            (row if field == "score" else row["chunk"])[field] = value
            with self.assertRaises(ValueError):
                ab.parse(json.dumps([row]), 10)

    def test_paired_run(self):
        binaries = {}
        for v, paths in [("baseline", "aab"), ("candidate", "baa")]:
            stub = self.out / (v + ".py")
            results = json.dumps([chunk(p) for p in paths])
            stub.write_text(f"""#!/usr/bin/env python3
import os, sys, pathlib
cache = pathlib.Path(os.environ["THEMBLE_CACHE_DIR"])
assert cache.parent == pathlib.Path.home()
cache.mkdir(exist_ok=True)
(cache / "index").write_text("abc")
print("dense_docs_encoded=3 build_ms=1.5", file=sys.stderr)
print({results!r} if sys.argv[2] != "miss" else "[]")
""")
            stub.chmod(0o755)
            binaries[v] = stub
        queries = [
            {
                "id": i,
                "repo": "repo",
                "category": "nl_feature",
                "query": p,
                "answer_files": [p],
                "corpus": self.out,
            }
            for i, p in enumerate(["a", "b", "miss"], 1)
        ]
        args = Namespace(out=self.out, k=10, warm_passes=2, timeout=5, seed=42)
        ab.measure(args, queries, binaries, {})
        rows = list(
            map(json.loads, (self.out / "samples.jsonl").read_text().splitlines())
        )
        for row in rows:
            row["ms"] = 1 if row["phase"] == "warm" else 10000

        def report(samples, same=False):
            return ab.report(samples, [1, 2, 3], 2, 10, same)

        result = report(rows)
        self.assertEqual(result["cold"][0]["cache_bytes"], 3)
        self.assertEqual(result["cold"][0]["instrumentation"]["build_ms"], 1.5)
        self.assertEqual(
            result["warm"]["all"]["baseline"], {"n": 6, "median_ms": 1, "p95_ms": 1}
        )
        self.assertEqual(
            [r["variant"] for r in rows if r["phase"] == "warm" and r["id"] == 1],
            ["baseline", "candidate", "candidate", "baseline"],
        )
        self.assertEqual(result["quality_by_pass"]["all"][0]["baseline"]["MRR@10"], 0.5)
        self.assertEqual(
            [
                (c["id"], c["baseline"], c["candidate"])
                for c in sorted(result["changes"], key=lambda x: x["id"])
                if c["metric"] == "rank" and c["pass_index"] == 1
            ],
            [(1, 1, 2), (2, 2, 1)],
        )
        self.assertFalse(report(rows, True)["valid"])
        for invalid in (rows[:-1], rows + [rows[-1]]):
            with self.assertRaises(ValueError):
                report(invalid)

    def test_nearest_rank(self):
        for n, p95 in [(1, 1), (19, 19), (20, 19), (21, 20), (40, 38)]:
            self.assertEqual(
                ab.latency([{"ms": i} for i in range(n, 0, -1)])["p95_ms"], p95
            )

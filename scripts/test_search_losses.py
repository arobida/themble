import json
import tempfile
import unittest
from argparse import Namespace
from pathlib import Path
from unittest.mock import patch

import search_losses as sl

Q = {
    "id": 101,
    "query": "example",
    "category": "scenario",
    "repo": "cobra",
    "corpus": ".",
    "answer_files": ["a"],
}
TARGET = {"path": "a", "symbol": "A.run", "declaration": 1, "required": [3, 4]}
LABEL = {"targets": [TARGET]}


def fixture(base, **changes):
    chunks = [
        {
            "id": i,
            "path": "a" if i < 2 else str(i),
            "start_line": 2 * i + 1,
            "end_line": 2 * i + 2,
        }
        for i in range(51)
    ]

    def rows(ids):
        # Scores tie. The trace's rank, not ID or score, determines order.
        return [{"rank": j, "id": i, "score": 0.5} for j, i in enumerate(ids, 1)]

    current = base
    stages = []
    for name in sl.STAGES:
        current = changes.get(name, current)
        stages.append({"name": name, "rows": rows(current)})
    trace = {
        "query": "example",
        "k": 10,
        "cutoff": 50,
        "chunks": chunks,
        "stages": stages,
        "semantic": rows(changes.get("semantic", base)),
        "sparse": rows(changes.get("sparse", base)),
    }
    return trace, [dict(chunks[i], score=0.5) for i in current]


class Losses(unittest.TestCase):
    def test_winner_change_vs_last_actual_loss(self):
        row = sl.diagnose(
            Q,
            LABEL,
            *fixture(
                [2, 3, 1],
                file=[3, 2, 1],
                query=[1, 3, 2],
                sibling=[2, 1, 3],
                graph=[1, 2, 3],
                saturation=[0, 1, 2, 3],
                filter=[0, 2, 3],
            ),
        )
        self.assertEqual(row["first_winner_change"], "file")
        self.assertIsNone(row["file"]["loss@1"])
        self.assertEqual(row["declaration_rank"], 1)
        self.assertEqual(row["implementation"]["loss@1"], "saturation")
        self.assertEqual(row["implementation"]["loss@10"], "filter")
        report = sl.summary([row])
        self.assertEqual(
            report["implementation"]["losses@1"]["saturation"],
            {"ids": [101], "count": 1},
        )

    def test_cutoff_and_insertion(self):
        channel = [0, *range(2, 51), 1]
        for stage in [None, "sibling", "graph"]:
            extra = {stage: [1, 0]} if stage else {}
            row = sl.diagnose(
                Q, LABEL, *fixture([0], semantic=channel, sparse=channel, **extra)
            )
            impl = row["implementation"]
            self.assertEqual(impl["ranks"]["semantic"], 51)
            self.assertIsNone(impl["ranks"]["fusion"])
            self.assertEqual(impl["loss@1"], None if stage else "cutoff")

    def test_fusion_channel_and_absence(self):
        trace, results = fixture([0, 1], sparse=[1, 0])
        self.assertEqual(
            sl.diagnose(Q, LABEL, trace, results)["implementation"]["loss@1"], "fusion"
        )
        label = {"targets": [dict(TARGET, required=[2, 3])]}
        row = sl.diagnose(Q, label, trace, results)
        self.assertEqual(row["implementation"]["loss@1"], "absent")
        self.assertEqual(row["absent_targets"], label["targets"])
        label["targets"].append(TARGET)
        row = sl.diagnose(Q, label, *fixture([0, 1]))
        self.assertEqual(row["implementation"]["loss@1"], "channel_rank")
        self.assertEqual(row["implementation_rank"], 2)
        self.assertNotIn(
            "implementation",
            sl.diagnose(Q, {"file_only": True, "targets": []}, trace, results),
        )

    def test_reject_malformed_or_mismatched_trace(self):
        trace, results = fixture([0, 1])
        with self.assertRaises(ValueError):
            sl.diagnose(Q, None, trace, results[::-1])
        trace["stages"][0]["rows"][1]["rank"] = 1
        with self.assertRaises(ValueError):
            sl.diagnose(Q, None, trace, results)

    def test_trace_on_off(self):
        trace, results = fixture([0, 1])

        def invoke(cmd, env, *args):
            if path := env.get("THEMBLE_TRACE_PATH"):
                Path(path).write_text(json.dumps(trace) + "\n")
            return results, 1

        with tempfile.TemporaryDirectory() as tmp:
            args = Namespace(out=Path(tmp), binary="stub", timeout=1)
            with patch.object(sl.ab, "invoke", side_effect=invoke):
                self.assertEqual(
                    sl.measure(Q, LABEL, args, {})["implementation_rank"], 2
                )
            with (
                patch.object(sl.ab, "invoke", side_effect=[([], 1), (results, 1)]),
                self.assertRaisesRegex(ValueError, "on/off"),
            ):
                sl.measure(Q, LABEL, args, {})

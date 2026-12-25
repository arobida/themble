"""Check a frozen candidate against two paired dev runs; never launch holdout.

python3 scripts/search_gate.py ORIGINAL_VS_TRIAL CORRECTED_VS_TRIAL [--member]
This is a necessary check, not a substitute for inspecting individual losses.
"""

import argparse
import json
from pathlib import Path

import eval_spans
import search_ab


def regressions(deltas, span_delta, member):
    failures = []
    for group, metric in [
        ("all", "MRR@10"),
        ("all", "R@5"),
        ("exact_symbol", "R@1"),
        ("scenario", "R@1"),
    ]:
        if deltas[group][metric] < 0:
            failures.append(f"{group} {metric}")
    if deltas["nl_feature"]["R@1"] < (0 if member else 1):
        failures.append("NL R@1")
    if span_delta < (1 if member else 0):
        failures.append("implementation R@1")
    return failures


def check(path, member):
    def read(name):
        return json.loads((path / name).read_text())

    meta = read("metadata.json")
    opts = meta["options"]
    if (
        not read("status.json")["valid"]
        or opts["split"] != "dev"
        or opts["k"] != 10
        or opts["warm_passes"] < 5
    ):
        raise ValueError(f"{path}: need a valid five-pass or longer dev run at k=10")
    manifest = search_ab.ROOT / "docs/eval_external.json"
    if search_ab.digest(manifest) != meta["manifest_sha256"]:
        raise ValueError("manifest changed")
    data = json.loads(manifest.read_text())
    pins = {n: r["rev"] for n, r in data["repos"].items() if r["split"] == "dev"}
    if pins != meta["repos"]:
        raise ValueError("wrong checkouts")
    ids = [q["id"] for q in data["queries"] if q["repo"] in pins]
    rows = list(map(json.loads, (path / "samples.jsonl").read_text().splitlines()))
    report = search_ab.report(rows, ids, opts["warm_passes"], 10, False)
    spans = eval_spans.report(meta, rows, eval_spans.load_labels())
    hits = {
        (s["variant"], s["pass_index"]): s["hits"]["implementation_rank"]["R@1"]
        for s in spans
    }
    failed = [] if report["within_latency_budget"] else ["warm latency"]
    for i in range(opts["warm_passes"]):
        delta = {g: s[i]["delta"] for g, s in report["quality_by_pass"].items()}
        gain = hits["candidate", i + 1] - hits["baseline", i + 1]
        failed.extend(f"pass {i + 1}: {f}" for f in regressions(delta, gain, member))
    identity = {
        k: meta[k] for k in ("manifest_sha256", "model_hashes", "flags", "repos")
    }
    identity.update(
        binary=meta["sources"]["candidate"]["sha256"],
        seed=opts["seed"],
        passes=opts["warm_passes"],
    )
    losses = sorted(
        {
            c["id"]
            for c in report["changes"]
            if c["metric"] == "rank" and c["baseline"] == 1
        }
    )
    if member and any(
        c["metric"] == "rank" and c["outcome"] == "loss" for c in report["changes"]
    ):
        failed.append("file rank regression")
    return identity, {
        "failed": failed,
        "lost_file_winners": losses,
        "samples_sha256": search_ab.digest(path / "samples.jsonl"),
        "baseline": meta["sources"]["baseline"]["sha256"],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("corrected", type=Path)
    parser.add_argument("--member", action="store_true")
    args = parser.parse_args()
    identity, original = check(args.original, args.member)
    trial, corrected = check(args.corrected, args.member)
    if identity != trial or original["baseline"] == corrected["baseline"]:
        parser.error("require the same candidate/config and distinct baselines")
    print(
        json.dumps(
            {
                "identity": identity,
                "original": original,
                "corrected": corrected,
                "labels_sha256": search_ab.digest(
                    eval_spans.DOCS / "eval_spans_dev.json"
                ),
            },
            indent=2,
        )
    )
    if original["failed"] or corrected["failed"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()

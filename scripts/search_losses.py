"""Diagnose pinned dev queries at k=10; never use these runs for timings.

python3 scripts/search_losses.py --binary target/release/themble --out target/losses

Loss buckets describe observed transitions, not causes. For a final miss we
report the last drop out of the relevant depth (ignoring temporary losses).
Before fusion the better of the two channel ranks is an optimistic reference,
not an earlier pipeline winner. Ranks here are chunk ranks, even for files.
"""

import argparse
import itertools
import json
import math
import os
from pathlib import Path

import eval_spans
import evalset
import search_ab as ab

K = 10
CHANNELS = ("semantic", "sparse")
STAGES = (
    "fusion",
    "file",
    "query",
    "sibling",
    "graph",
    "rerank",
    "saturation",
    "top_k",
    "filter",
)


def span(c):
    return c["path"], c["start_line"], c["end_line"]


def snapshots(trace, query, results):
    if (trace["query"], trace["k"], trace["cutoff"]) != (query, K, 5 * K):
        raise ValueError("wrong trace query, k or cutoff")
    chunks = {c["id"]: c for c in trace["chunks"]}
    if len(chunks) != len(trace["chunks"]):
        raise ValueError("duplicate trace chunk")
    if tuple(s["name"] for s in trace["stages"]) != STAGES:
        raise ValueError("unexpected trace stages")
    ordered = {name: trace[name] for name in CHANNELS}
    ordered.update({s["name"]: s["rows"] for s in trace["stages"]})
    for name, rows in ordered.items():
        rows = sorted(rows, key=lambda r: r["rank"])
        if len({r["id"] for r in rows}) != len(rows):
            raise ValueError(f"duplicate candidate in {name}")
        for i, row in enumerate(rows, 1):
            if row["rank"] != i or not math.isfinite(row["score"]):
                raise ValueError(f"invalid ranking in {name}")
        ordered[name] = [chunks[r["id"]] for r in rows]
    if list(map(span, ordered["filter"])) != list(map(span, results)):
        raise ValueError("trace does not match returned chunks")
    return chunks.values(), ordered


def rank(items, match):
    return next((i for i, c in enumerate(items, 1) if match(c)), None)


def loss(ranks, indexed, cutoff, depth):
    """Partition misses; a later recovery supersedes any earlier loss."""
    if (ranks["filter"] or math.inf) <= depth:
        return None
    for before, after in reversed(list(itertools.pairwise(STAGES))):
        if (ranks[before] or math.inf) <= depth:
            return after
    if not indexed:
        return "absent"
    best = min(ranks[name] or math.inf for name in CHANNELS)
    if best > cutoff:
        return "cutoff"
    return "fusion" if best <= depth else "channel_rank"


def diagnose(q, label, trace, results):
    chunks, ordered = snapshots(trace, q["query"], results)
    winners = {s: span(ordered[s][0]) if ordered[s] else None for s in STAGES}
    row = {
        "id": q["id"],
        "repo": q["repo"],
        "category": q["category"],
        "first_winner_change": next(
            (b for a, b in itertools.pairwise(STAGES) if winners[a] != winners[b]), None
        ),
        "winners": winners,
        "chunks": results,
    }

    def analyze(match):
        indexed = any(map(match, chunks))
        ranks = {name: rank(items, match) for name, items in ordered.items()}
        return {
            "indexed": indexed,
            "ranks": ranks,
            "loss@1": loss(ranks, indexed, trace["cutoff"], 1),
            "loss@10": loss(ranks, indexed, trace["cutoff"], K),
        }

    row["file"] = analyze(lambda c: c["path"] in q["answer_files"])
    if label and not label.get("file_only"):
        targets = label["targets"]
        row["implementation"] = analyze(
            lambda c: any(eval_spans.hit(c, t) for t in targets)
        )
        row.update(eval_spans.score(results, targets))
        row["absent_targets"] = [
            t for t in targets if not any(eval_spans.hit(c, t) for c in chunks)
        ]
    return row


def summary(rows):
    report = {}
    for metric in ("file", "implementation"):
        group = [r for r in rows if metric in r]
        stats = report[metric] = {"n": len(group)}
        for depth in (1, K):
            buckets = {
                name: [] for name in ("absent", "cutoff", "channel_rank", *STAGES)
            }
            hits = 0
            for r in group:
                stage = r[metric][f"loss@{depth}"]
                if stage is None:
                    hits += 1
                else:
                    buckets[stage].append(r["id"])
            stats[f"R@{depth}"] = hits
            stats[f"losses@{depth}"] = {
                s: {"count": len(ids), "ids": ids} for s, ids in buckets.items()
            }
            if metric == "implementation":
                stats[f"declaration@{depth}"] = sum(
                    (r["declaration_rank"] or math.inf) <= depth for r in group
                )
    report["oversized"] = [
        {"id": r["id"], **hit} for r in rows for hit in r.get("oversized", [])
    ]
    return report


def measure(q, label, args, models):
    home = args.out / q["repo"]
    home.mkdir(exist_ok=True)
    trace = home / f"{q['id']}.jsonl"
    env = {
        k: v
        for k, v in os.environ.items()
        if not k.startswith(("THEMBLE_", "RUST_LOG"))
    }
    env.update(
        models,
        HOME=str(home),
        THEMBLE_CACHE_DIR=str(home / "cache"),
        HF_HUB_OFFLINE="1",
    )
    cmd = [args.binary, "search", q["query"], q["corpus"], "--json", "-k", str(K)]
    plain, _ = ab.invoke(cmd, env, args.timeout, trace.with_suffix(".plain.stderr"), K)
    env["THEMBLE_TRACE_PATH"] = str(trace)
    traced, _ = ab.invoke(cmd, env, args.timeout, trace.with_suffix(".trace.stderr"), K)
    if traced != plain:
        raise ValueError(f"#{q['id']}: trace on/off results differ")
    return diagnose(q, label, json.loads(trace.read_bytes()), traced)


def run(args):
    queries, pins, manifest = evalset.paired_set(ab.ROOT, args.repos, "dev", args.out)
    labels = eval_spans.load_labels()
    expected = {(pins[q["repo"]], str(q["id"])): q["repo"] for q in queries}
    for sha, group in labels.items():
        for key, label in group.items():
            if expected.get((sha, key)) != label["repo"]:
                raise ValueError(f"stale span label {sha} #{key}")
    models = {
        "THEMBLE_MODEL_PATH": ab.model("THEMBLE_MODEL_PATH", "blink-code-16M-int8"),
        "THEMBLE_SPARSE_MODEL_PATH": ab.model("THEMBLE_SPARSE_MODEL_PATH", "shimmer"),
    }
    ab.save(
        args.out / "metadata.json",
        {
            "repos": pins,
            "binary_sha256": ab.digest(args.binary),
            "manifest_sha256": ab.digest(manifest),
            "labels": labels,
            "models": models,
            "k": K,
        },
    )
    rows = []
    with (args.out / "queries.jsonl").open("w") as stream:
        for q in queries:
            label = labels.get(pins[q["repo"]], {}).get(str(q["id"]))
            row = measure(q, label, args, models)
            print(json.dumps(row), file=stream, flush=True)
            rows.append(row)
    ab.save(args.out / "summary.json", summary(rows))
    print(args.out / "summary.json")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument(
        "--repos", type=Path, default=Path.home() / ".cache/themble-eval"
    )
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--timeout", type=int, default=120)
    args = parser.parse_args()
    args.binary = args.binary.resolve(strict=True)
    args.repos = args.repos.resolve()
    args.out = args.out.resolve()
    args.out.mkdir(parents=True)
    run(args)


if __name__ == "__main__":
    main()

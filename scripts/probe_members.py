"""Measure related-search sibling concentration on dev anchors, not relevance.

For a representation trial binary, --enriched repeats each raw query with
THEMBLE_RELATED_METADATA enabled. Keep tokenizer instrumentation out of timings.
"""

import argparse
import os
from pathlib import Path

import eval_spans
import evalset
import search_ab as ab


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--binary", required=True, type=Path)
    p.add_argument("--repos", default=Path.home() / ".cache/themble-eval", type=Path)
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--enriched", action="store_true")
    args = p.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True)
    queries, pins, _ = evalset.paired_set(ab.ROOT, args.repos.resolve(), "dev", out)
    labels = eval_spans.load_labels()
    env = {k: v for k, v in os.environ.items() if not k.startswith("THEMBLE_")}
    env.update(
        THEMBLE_MODEL_PATH=ab.model("THEMBLE_MODEL_PATH", "blink-code-16M-int8"),
        THEMBLE_SPARSE_MODEL_PATH=ab.model("THEMBLE_SPARSE_MODEL_PATH", "shimmer"),
        HF_HUB_OFFLINE="1",
        THEMBLE_CACHE_STATS="1",
        THEMBLE_MEASURE_TOKENS="1",
    )
    rows = []
    for q in queries:
        repo = q["repo"]
        label = labels[pins[repo]].get(str(q["id"]))
        if not label or label.get("file_only"):
            continue
        target = label["targets"][0]
        path = target["path"]
        line = target["required"][0]
        cmd = [
            args.binary.resolve(),
            "find-related",
            path,
            str(line),
            q["corpus"],
            "--json",
            "-k",
            "10",
        ]
        home = out / repo
        home.mkdir(exist_ok=True)
        env.update(HOME=str(home), THEMBLE_CACHE_DIR=str(home / "cache"))
        for recipe in ["raw", "enriched"] if args.enriched else ["raw"]:
            run_env = env.copy()
            if recipe == "enriched":
                run_env["THEMBLE_RELATED_METADATA"] = "1"
            chunks, _ = ab.invoke(
                cmd, run_env, 120, home / f"{q['id']}-{recipe}.stderr", 10
            )
            rows.append(
                {
                    "id": q["id"],
                    "recipe": recipe,
                    "path": path,
                    "line": line,
                    "same_file": sum(c["path"] == path for c in chunks),
                    "chunks": chunks,
                }
            )
    ab.save(
        out / "related.json",
        {"binary": ab.digest(args.binary), "pins": pins, "rows": rows},
    )
    for recipe in ["raw", "enriched"]:
        subset = [r for r in rows if r["recipe"] == recipe]
        if subset:
            print(
                recipe,
                len(subset),
                sum(r["same_file"] for r in subset),
                sum(len(r["chunks"]) for r in subset),
            )


if __name__ == "__main__":
    main()

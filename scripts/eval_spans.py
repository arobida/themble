"""Score warm search_ab samples: python3 scripts/eval_spans.py RUN_DIR

Ranks are one-based chunk positions at k=10, without file deduplication.
Targets are alternatives, including the conversion and default policy in #179.
#132 asks for a script rather than a member. File-only labels are excluded.
Oversized hits (>100 source lines by default) are flagged, not discounted.
"""

import argparse
import json
from pathlib import Path

DOCS = Path(__file__).resolve().parents[1] / "docs"


def load_labels():
    return json.loads((DOCS / "eval_spans_dev.json").read_text())


def hit(chunk, target):
    return chunk["path"] == target["path"] and all(
        chunk["start_line"] <= line <= chunk["end_line"] for line in target["required"]
    )


def score(chunks, targets, oversized=100):
    result = {"implementation_rank": None, "declaration_rank": None, "oversized": []}
    for rank, chunk in enumerate(chunks[:10], 1):
        start, end = chunk["start_line"], chunk["end_line"]
        if not 1 <= start <= end:
            raise ValueError("invalid chunk coordinates")
        for target in targets:
            if chunk["path"] != target["path"]:
                continue
            if (
                start <= target["declaration"] <= end
                and result["declaration_rank"] is None
            ):
                result["declaration_rank"] = rank
            if hit(chunk, target):
                if result["implementation_rank"] is None:
                    result["implementation_rank"] = rank
                if end - start + 1 > oversized:
                    result["oversized"].append(
                        {
                            "rank": rank,
                            "symbol": target["symbol"],
                            "path": chunk["path"],
                            "start_line": start,
                            "end_line": end,
                        }
                    )
    return result


def report(metadata, samples, labels, oversized=100):
    queries = {}
    for sha, entries in labels.items():
        for key, label in entries.items():
            if metadata["repos"].get(label["repo"]) != sha:
                raise ValueError(f"wrong repository revision for #{key}")
            if not label.get("file_only"):
                queries[int(key)] = label
    groups = {
        (variant, i): {}
        for variant in ("baseline", "candidate")
        for i in range(1, metadata["options"]["warm_passes"] + 1)
    }
    for row in samples:
        i = row["id"]
        if row["phase"] != "warm" or i not in queries:
            continue
        group = groups[row["variant"], row["pass_index"]]
        if i in group or row["repo"] != queries[i]["repo"]:
            raise ValueError(f"duplicate or mismatched sample #{i}")
        group[i] = score(row["chunks"], queries[i]["targets"], oversized)
    output = []
    for (variant, index), group in groups.items():
        if group.keys() != queries.keys():
            raise ValueError(
                f"missing {variant} pass {index}: {queries.keys() - group.keys()}"
            )
        counts = {
            metric: {
                f"R@{k}": sum((r[metric] or 11) <= k for r in group.values())
                for k in (1, 5, 10)
            }
            for metric in ("implementation_rank", "declaration_rank")
        }
        output.append(
            {
                "variant": variant,
                "pass_index": index,
                "n": len(group),
                "hits": counts,
                "queries": group,
            }
        )
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument(
        "--oversized",
        type=int,
        default=100,
        help="flag hits longer than this many lines",
    )
    args = parser.parse_args()
    metadata = json.loads((args.run / "metadata.json").read_text())
    with (args.run / "samples.jsonl").open() as stream:
        result = report(
            metadata, map(json.loads, stream), load_labels(), args.oversized
        )
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

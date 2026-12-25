"""Measure the evidence shown in search text output:
python3 scripts/eval_focus.py BASELINE CANDIDATE REPOS_DIR [--flags=--focus=600]

--flags goes to the candidate's text run only, since --focus rejects --json.
Each labelled query is scored on its first top-K hit covering an accepted target.
Exits 1 if the two binaries' JSON hits differ; any failed or unparseable run aborts.
"""

import argparse
import json
import math
import os
import re
import shlex
import statistics
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from eval_spans import DOCS, hit, load_labels

LINE = re.compile(r"  L(\d+): ")


def parse(text, hits):
    """Line numbers displayed for each JSON hit, in order."""
    lines = text.split("\n")
    shown, at = [], 0
    for rank, item in enumerate(hits, 1):
        chunk = item["chunk"]
        start, end = chunk["start_line"], chunk["end_line"]
        head = f"## {rank}. {chunk['file_path']}:{start}-{end}  [score="
        if rank == 1:
            at = next((i for i, x in enumerate(lines) if x.startswith(head)), len(lines))
        if at >= len(lines) or not lines[at].startswith(head):
            raise ValueError(f"text and JSON disagree at hit {rank}: {head}")
        at += 1
        if lines[at : at + 1] == ["```"]:
            # Consume the exact JSON body, so fences or headers inside it are inert.
            body = [*chunk["content"].strip().split("\n"), "```"]
            at += 1
            if lines[at : at + len(body)] != body:
                raise ValueError(f"full body differs from JSON at hit {rank}")
            at += len(body)
            numbers = set(range(start, end + 1))
        else:
            numbers = set()
            while at < len(lines) and (match := LINE.match(lines[at])):
                numbers.add(int(match[1]))
                at += 1
            if not numbers or not start <= min(numbers) <= max(numbers) <= end:
                raise ValueError(f"missing or out-of-span lines at hit {rank}")
        shown.append(numbers)
        if lines[at : at + 1] != [""]:
            raise ValueError(f"unexpected text after hit {rank}")
        at += 1
    rest = lines[at:] if hits else [x for x in lines if x.startswith("## 1. ")]
    if any(rest):
        raise ValueError("text has more than the JSON hits")
    return shown


def score(hits, shown, targets):
    """Evidence shown by the first hit covering a target, or None if uncovered."""
    for item, numbers in zip(hits, shown):
        chunk = dict(item["chunk"], path=item["chunk"]["file_path"])
        for target in targets:
            if hit(chunk, target):
                required = set(target["required"])
                return {
                    "shown": len(required & numbers),
                    "total": len(required),
                    "complete": required <= numbers,
                    "declaration": target["declaration"] in numbers,
                }
    return None


def sizes(values):
    ordered = sorted(values)
    p95 = ordered[math.ceil(0.95 * len(ordered)) - 1]
    return f"median {statistics.median(ordered):g} p95 {p95} max {ordered[-1]}"


def report(rows, labels):
    """rows: dicts with id, category and per-variant hits, shown, bytes."""
    out, scores = [], {}
    for name in ("baseline", "candidate"):
        scores[name] = {
            r["id"]: score(r[name]["hits"], r[name]["shown"], labels[r["id"]])
            for r in rows
            if r["id"] in labels
        }
        found = [s for s in scores[name].values() if s]
        out += [
            f"{name}: labelled {len(scores[name])}, covered {len(found)}, "
            f"complete {sum(s['complete'] for s in found)}, "
            f"lines {sum(s['shown'] for s in found)}/{sum(s['total'] for s in found)}, "
            f"declarations {sum(s['declaration'] for s in found)}",
            f"  bytes all: {sizes([r[name]['bytes'] for r in rows])}",
        ]
        for category in sorted({r["category"] for r in rows}):
            values = [r[name]["bytes"] for r in rows if r["category"] == category]
            out.append(f"  bytes {category}: {sizes(values)}")
    for title, key in (("completeness", "complete"), ("lines shown", "shown")):
        for word, sign in (("wins", 1), ("losses", -1)):
            ids = [
                i
                for i, before in scores["baseline"].items()
                if sign
                * ((scores["candidate"][i] or {}).get(key, 0) - (before or {}).get(key, 0))
                > 0
            ]
            out.append(f"{title} {word}: {ids}")
    differ = [r["id"] for r in rows if r["baseline"]["hits"] != r["candidate"]["hits"]]
    out.append(f"JSON hits differ: {differ}")
    return "\n".join(out), differ


def search(binary, query, repo, k, *extra):
    # Bytes, not text mode: universal newlines would rewrite CRLF chunk bodies.
    return subprocess.run(
        [binary, "search", query, str(repo), "-k", str(k), *extra],
        capture_output=True,
        check=True,
        timeout=120,
    ).stdout


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("baseline")
    parser.add_argument("candidate")
    parser.add_argument("repos", type=Path)
    parser.add_argument("--flags", default="", help="extra candidate flags")
    parser.add_argument("-k", type=int, default=5)
    parser.add_argument("--jobs", type=int, default=min(4, os.cpu_count() or 1))
    args = parser.parse_args()
    data = json.loads((DOCS / "eval_external.json").read_text())
    queries = [q for q in data["queries"] if data["repos"][q["repo"]]["split"] == "dev"]
    labels = {
        int(key): label["targets"]
        for entries in load_labels().values()
        for key, label in entries.items()
        if not label.get("file_only")
    }
    if missing := labels.keys() - {q["id"] for q in queries}:
        raise ValueError(f"labels without a dev query: {missing}")
    variants = {
        "baseline": (str(Path(args.baseline).resolve()), []),
        "candidate": (str(Path(args.candidate).resolve()), shlex.split(args.flags)),
    }
    # Build each index serially so concurrent runs do not race to write it.
    first = {q["repo"]: q["query"] for q in queries}
    for binary in dict.fromkeys(binary for binary, _ in variants.values()):
        for repo, query in first.items():
            search(binary, query, args.repos / repo, args.k, "--json")

    def run(query):
        row = {"id": query["id"], "category": query["category"]}
        for name, (binary, flags) in variants.items():
            common = (binary, query["query"], args.repos / query["repo"], args.k)
            try:
                text = search(*common, *flags)
                hits = json.loads(search(*common, "--json"))
                shown = parse(text.decode(), hits)
            except Exception as error:
                detail = getattr(error, "stderr", b"") or b""
                raise RuntimeError(
                    f"#{query['id']} {name}: {error} {detail.decode(errors='replace')}"
                ) from error
            row[name] = {"hits": hits, "shown": shown, "bytes": len(text)}
        return row

    with ThreadPoolExecutor(args.jobs) as pool:
        rows = list(pool.map(run, queries))
    text, differ = report(rows, labels)
    print(text)
    return 1 if differ else 0


if __name__ == "__main__":
    raise SystemExit(main())

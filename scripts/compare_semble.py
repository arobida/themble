"""Usage: python3 scripts/compare_semble.py <corpus-dir> <eval.json>. For docs/eval_external.json, <corpus-dir> is where its repos get cloned. Compares themble vs semble (both on PATH): R@1/5/10, MRR per category, latency, k=5 text output bytes."""
import json, subprocess, sys, time, statistics
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from evalset import load
corpus, eval_path = sys.argv[1:3]
Q = load(eval_path, corpus)
TOOLS = {
 "themble": (lambda q: ["themble","search",q["query"],q["corpus"],"--json","-k","10"], lambda o: [r["chunk"]["file_path"] for r in json.loads(o or "[]")]),
 "semble":  (lambda q: ["semble","search",q["query"],q["corpus"],"--format","json","-k","10"], lambda o: [r["file_path"] for r in json.loads(o or "{}").get("results",[])]),
}
TEXT = {"themble": lambda q: ["themble","search",q["query"],q["corpus"],"--compact","-k","5"],
        "semble":  lambda q: ["semble","search",q["query"],q["corpus"],"--format","text","-k","5"]}
res = {}
for name,(cmd,parse) in TOOLS.items():
    stats = defaultdict(lambda: [0,0,0,0,0.0]); times=[]; ranks={}
    for q in Q:
        t=time.perf_counter(); o=subprocess.run(cmd(q),capture_output=True,text=True); times.append(time.perf_counter()-t)
        files=[]
        for f in parse(o.stdout):
            f=f.removeprefix(q["corpus"].rstrip("/")+"/").removeprefix("./")
            if f not in files: files.append(f)
        rank=next((i+1 for i,f in enumerate(files) if f in q["answer_files"]),None); ranks[q["id"]]=rank
        for k in q["groups"]:
            s=stats[k]; s[0]+=1; s[1]+=rank==1; s[2]+=bool(rank and rank<=5); s[3]+=bool(rank and rank<=10); s[4]+=1/rank if rank else 0
    # Only sizes are measured here, so running in parallel cannot skew the latency numbers above.
    with ThreadPoolExecutor(4) as pool: tbytes=list(pool.map(lambda q: len(subprocess.run(TEXT[name](q),capture_output=True).stdout),Q))
    res[name]=(stats,times,ranks,tbytes)
cats=["all"]+sorted(k for k in res["themble"][0] if k!="all")
print(f"{'cat':<14}{'n':>4} | {'tool':<8}{'R@1':>6}{'R@5':>6}{'R@10':>6}{'MRR':>7}")
for c in cats:
    for name in res:
        n,r1,r5,r10,rr=res[name][0][c]; print(f"{c:<14}{n:>4} | {name:<8}{r1/n:>6.0%}{r5/n:>6.0%}{r10/n:>6.0%}{rr/n:>7.3f}")
for name,(_,t,_,b) in res.items():
    t=sorted(t); print(f"{name}: latency median {statistics.median(t)*1000:.0f}ms p95 {t[int(len(t)*.95)]*1000:.0f}ms | k=5 text output median {statistics.median(b)}B mean {statistics.mean(b):.0f}B")
rt,rs=res["themble"][2],res["semble"][2]
key=lambda r: r or 99
print("themble better:",sum(key(rt[i])<key(rs[i]) for i in rt),"semble better:",sum(key(rs[i])<key(rt[i]) for i in rt),"tie:",sum(key(rs[i])==key(rt[i]) for i in rt))
for q in Q:
    a,b=rt[q["id"]],rs[q["id"]]
    if key(a)!=key(b) and (key(a)>5 or key(b)>5): print(f"  diff #{q['id']} [{q['category']}] {q['query']!r}: themble={a} semble={b}")

"""Drives `themble mcp` with the official MCP client.

uv run --no-project --with mcp python tools/mcp_check.py THEMBLE_BINARY
"""
import asyncio
import subprocess
import sys
import time
from pathlib import Path

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

BINARY, ROOT = str(Path(sys.argv[1]).resolve()), str(Path(__file__).resolve().parent.parent)
REMOTE = "https://github.com/MinishLab/watertemplate"


async def main():
    async with stdio_client(StdioServerParameters(command=BINARY, args=["mcp"], cwd=ROOT)) as (r, w), ClientSession(r, w) as s:
        await s.initialize()
        assert [t.name for t in (await s.list_tools()).tools] == ["search", "find_related"]

        async def call(name, **args):
            start = time.time()
            result = await s.call_tool(name, args)
            print(f"{name} {args}: {time.time() - start:.2f}s")
            return result.isError if hasattr(result, "isError") else result.is_error, result.content[0].text

        for mode in ("compact", "outline", "group"):
            cli = subprocess.run([BINARY, "search", "clone a git url", ".", f"--{mode}", "--lang", "blood,py"], cwd=ROOT, capture_output=True, text=True)
            assert await call("search", query="clone a git url", format=mode, lang=["blood", "py"]) == (False, cli.stdout), mode
        full = await call("search", query="clone a git url", repo=ROOT, format="full", top_k=3)
        assert not full[0] and "## 1. " in full[1]
        where = full[1].split("## 1. ")[1].split()[0]
        file, line = where.rsplit(":", 1)
        related = await call("find_related", file_path=file, line=int(line.split("-")[0]))
        assert not related[0] and "Chunks related" in related[1]
        for bad in ({}, {"query": "x", "top_k": 0}, {"query": "x", "repo": "/nowhere"}, {"query": "x", "repo": "file:///etc"},
                    {"query": "x", "repo": "ext::sh -c id"}, {"query": "x", "format": "pdf"}, {"query": "x", "other": 1}):
            failed, text = await call("search", **bad)
            assert failed, bad
            print("   refused:", text)
        assert (await call("find_related", file_path="none.py", line=1))[0]
        for _ in range(2):
            print("  ", (await call("search", query="install", repo=REMOTE, include_text_files=True))[1][:80].replace("\n", " "))


asyncio.run(main())
print("ok")

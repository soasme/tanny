"""Run every example of the docs and compare what it prints with the docs.

Each example's file is written to a fresh directory, each command runs there
with `tanny` the binary given, and the output must be the fence under it,
character for character. `--write` fills the fences in from the run instead.

    python3 scripts/check_docs.py target/release/tanny tests/temporal-typing/typescript/dist/src/cli.js
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from _docs_examples import examples

ROOT = Path(__file__).resolve().parent.parent
PAGES = ["README.md", "docs/manual.md", "docs/plain.md", "docs/plain-properties.md", "docs/react.md", "docs/testing.md"]


def run(command: str, cwd: Path, env: dict[str, str]) -> str:
    done = subprocess.run(["sh", "-c", command], cwd=cwd, env=env, capture_output=True, text=True, timeout=300)
    return (done.stdout + done.stderr).rstrip("\n")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("tanny")
    ap.add_argument("frontend", help="the TypeScript front-end, temporal-typing's typescript/dist/src/cli.js")
    ap.add_argument("--write", action="store_true", help="write the output into the docs")
    args = ap.parse_args()
    env = {**os.environ, "PATH": f"{Path(args.tanny).resolve().parent}{os.pathsep}{os.environ['PATH']}"}
    env["TANNY_TYPESCRIPT"] = str(Path(args.frontend).resolve())

    failed = count = 0
    for page in PAGES:
        path = ROOT / page
        lines = path.read_text(encoding="utf-8").split("\n")
        edits: list[tuple[int, int, list[str]]] = []
        for tabs in examples(lines):
            for g in tabs.groups:
                with tempfile.TemporaryDirectory() as tmp:
                    (Path(tmp) / g.file).parent.mkdir(parents=True, exist_ok=True)
                    (Path(tmp) / g.file).write_text("\n".join(g.code.body) + "\n", encoding="utf-8")
                    for r in g.runs:
                        got = run(r.command, Path(tmp), env)
                        want = "\n".join(r.output.body) if r.output else ""
                        count += 1
                        if got == want:
                            continue
                        if args.write and r.output:
                            edits.append((r.output.first + 1, r.output.last, got.split("\n")))
                            continue
                        failed += 1
                        print(f"{page}:{g.code.first + 1}: `{r.command}` prints\n{got}\nthe docs have\n{want}\n", file=sys.stderr)
        for first, last, body in sorted(edits, reverse=True):
            lines[first:last] = body
        if edits:
            path.write_text("\n".join(lines), encoding="utf-8")
    print(f"{count} commands run, {failed} differ from the docs")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())

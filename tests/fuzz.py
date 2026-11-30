"""Fuzz tanny against what Python means.

    python3 tests/fuzz.py diff TANNY [--runs N] [--seed S]
    python3 tests/fuzz.py frontend TANNY [--runs N] [--seed S]
    python3 tests/fuzz.py crash TANNY [--runs N] [--seed S]
    python3 tests/fuzz.py replay TANNY FILE...

`diff` checks random specifications (tests/generate.py) with tanny and with
the reference checker (tests/reference.py), which runs the Python, and
they must agree: a PASS on as many distinct states; a FAIL of a kind, name
and trace length the reference finds in the first round of its search
that finds any; an ERROR of the same code. tanny may refuse what the
reference checks (an ERROR a user can read), never give an internal error
or another verdict.

`frontend` reads files with tanny and with temporal-typing's front-end,
the reference of checker.md §1, and they must give the same diagnostics,
by line, code and severity: the suite's files, the front-end's own
fixtures, mutants of them, and random specifications.

`crash` mutates the suite's and examples' files and checks them: tanny
must exit 0, 1 or 2 within its time, never panic, and never give an
internal error.

Each case that fails is written to .obj/fuzz/, with what differed;
`replay` judges such files again, as `diff` would.
"""

from __future__ import annotations

import argparse
import json
import random
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tests"))
import generate  # noqa: E402
import reference  # noqa: E402

SUITE = ROOT / "tests/temporal-typing"
sys.path.insert(0, str(SUITE / "fuzz"))
from mutate import mutate  # noqa: E402
from temporal_typing.frontend import load  # noqa: E402

OUT = ROOT / ".obj/fuzz"
TIMEOUT = 60
READ_TIMEOUT = 10  # what temporal-typing's front-end reads in well under a second
REFUSALS = {"unsupported", "bad-arity", "unknown-name", "bad-write", "missing-domain", "vacuous", "level-error"}


def tanny(exe: str, path: Path, model: str = "model", workers: int = 1) -> dict:
    run = subprocess.run([exe, "check", "--json", "--workers", str(workers), "-m", model, str(path)],
                         capture_output=True, text=True, timeout=TIMEOUT, cwd=path.parent)
    if run.returncode not in (0, 1, 2) or not run.stdout.strip():
        return {"verdict": "CRASH", "kind": str(run.returncode), "detail": run.stderr[-2000:]}
    vs = json.loads(run.stdout)["verdicts"]
    return vs[0] if vs else {"verdict": "NONE", "kind": None, "detail": ""}


def compare(ref: reference.Result, got: dict) -> str | None:
    """None when tanny's verdict is Python's, else what differs."""
    v, kind = got["verdict"], got.get("kind")
    if v == "ERROR" and kind == "internal" or v in ("CRASH", "NONE"):
        return f"tanny {v} {kind}: {got.get('detail', '')[:600]}"
    if ref.verdict == "ERROR":
        # both refuse: which diagnostic comes first is the frontend mode's to compare
        return None if v == "ERROR" else f"reference ERROR {ref.kind}, tanny {v} {kind}"
    if v == "ERROR" and kind in REFUSALS:
        return None
    if ref.verdict == "PASS":
        if v != "PASS":
            return f"reference PASS ({ref.distinct} states), tanny {v} {kind} {got.get('name')}: {got.get('detail')}"
        n = int(got["detail"].split(" states")[0])
        return None if n == ref.distinct else f"PASS on {ref.distinct} states by the reference, {n} by tanny"
    if v != "FAIL":
        return f"reference FAIL {sorted(ref.first)}, tanny {v} {kind}: {got.get('detail')}"
    length = len(got["trace"])
    name = got.get("name") or ""
    for k, n, depth in ref.first:
        # a failure evaluating an initial state comes with no trace: a
        # runtime error, or an assert in a function a contract calls
        lengths = (depth, 0) if k in ("runtime", "assertion") and depth == 1 else (depth,)
        if k == kind and (n == name or k in ("runtime", "deadlock", "assumption")) and length in lengths:
            return None
    return f"reference FAIL {sorted(ref.first)}, tanny FAIL {kind} {name} at trace length {length}: {got.get('detail')}"


def judge(exe: str, path: Path, tally: Counter[str], model: str = "model") -> str | None:
    """What differs between tanny and the reference on ``path``, if anything."""
    try:
        ref = reference.check(path, model)
    except reference.Skip as s:
        tally[f"skipped: {s}"] += 1
        return None
    got = tanny(exe, path, model)
    why = compare(ref, got)
    if why is None:
        if ref.verdict != "ERROR" and got["verdict"] == "ERROR":
            tally[f"refused: {got['kind']}"] += 1
        else:
            tally[f"agree: {got['verdict']} {got.get('kind') or ''}".rstrip()] += 1
    return why


def report(tally: Counter[str], n: int, bad: int) -> int:
    for k, c in sorted(tally.items(), key=lambda kv: -kv[1]):
        print(f"{c:6d}  {k}")
    print(f"{n} cases, {bad} differ")
    return 1 if bad else 0


def diff(args) -> int:
    rng = random.Random(args.seed)
    tally: Counter[str] = Counter()
    bad = 0
    with tempfile.TemporaryDirectory() as tmp:
        for i in range(args.runs):
            src = generate.spec(random.Random(rng.getrandbits(64)))
            path = Path(tmp) / f"case{i}.py"
            path.write_text(src)
            why = judge(args.tanny, path, tally)
            if why is None:
                continue
            bad += 1
            OUT.mkdir(parents=True, exist_ok=True)
            saved = OUT / f"diff-{args.seed}-{i}.py"
            saved.write_text(src + "\n# " + why.replace("\n", "\n# ") + "\n")
            if args.verbose:
                print(f"DIFF {saved.relative_to(ROOT)}: {why[:300]}", flush=True)
    return report(tally, args.runs, bad)


def models(path: Path) -> list[str]:
    """The names a file binds to a ``Model(...)``."""
    import ast

    return [t.id for node in ast.parse(path.read_text()).body if isinstance(node, ast.Assign)
            and isinstance(node.value, ast.Call) and getattr(node.value.func, "id", None) == "Model"
            for t in node.targets if isinstance(t, ast.Name)]


def replay(args) -> int:
    tally: Counter[str] = Counter()
    bad = n = 0
    for f in args.files:
        path = Path(f).resolve()
        for m in models(path):
            n += 1
            why = judge(args.tanny, path, tally, m)
            if why is not None:
                bad += 1
                print(f"DIFF {f}::{m}: {why[:300]}", flush=True)
    return report(tally, n, bad)


def corpus() -> list[Path]:
    """The files the front-end and crash modes start from."""
    dirs = [SUITE / "tests/checker", SUITE / "tests/conformance", SUITE / "examples"]
    return sorted(p for d in dirs for p in d.rglob("*.py") if "__pycache__" not in p.parts)


def staged(tmp: Path, original: Path, text: str) -> Path:
    """``text`` in the place of ``original``, beside a copy of its siblings,
    for the imports it makes."""
    import shutil

    where = Path(tmp) / "case"
    if where.exists():
        shutil.rmtree(where)
    shutil.copytree(original.parent, where, ignore=shutil.ignore_patterns("__pycache__"))
    path = where / original.name
    path.write_text(text)
    return path


def diagnostics_python(path: Path) -> set[tuple[str, int, str, str]]:
    program = load([str(path)])
    return {(Path(d.location.path).name, d.location.line, d.code, d.severity) for d in program.diagnostics}


def diagnostics_tanny(exe: str, path: Path) -> set[tuple[str, int, str, str]] | str:
    try:
        run = subprocess.run([exe, "check", "--json", "-m", "-", str(path)], capture_output=True, text=True,
                             timeout=READ_TIMEOUT, cwd=path.parent)
    except subprocess.TimeoutExpired:
        return f"no diagnostics in {READ_TIMEOUT}s"
    if run.returncode not in (0, 1, 2):
        return f"exit {run.returncode}: {run.stderr[-1000:]}"
    out = set()
    for d in json.loads(run.stdout)["diagnostics"]:
        loc, rest = d.split(": ", 1)
        file, line = loc.split(":")[:2]
        code = rest.split(" ", 1)[0]
        severity = "warning" if code in ("unannotated-mutator", "symmetry-dropped", "unused-domain") else "error"
        out.add((Path(file).name, int(line), code, severity))
    return out


def frontend(args) -> int:
    rng = random.Random(args.seed)
    files = corpus()
    tally: Counter[str] = Counter()
    bad = 0
    with tempfile.TemporaryDirectory() as tmp:
        for i in range(args.runs):
            if i < len(files):
                original, text = files[i], files[i].read_text()
            elif i % 2:
                original = rng.choice(files)
                text = mutate(original.read_text(), random.Random(rng.getrandbits(64)))
            else:
                original = Path(tmp) / "gen" / "case.py"
                text = generate.spec(random.Random(rng.getrandbits(64)))
            if original.parent == Path(tmp) / "gen":
                original.parent.mkdir(exist_ok=True)
                original.write_text(text)
            path = staged(Path(tmp), original, text)
            want = diagnostics_python(path)
            got = diagnostics_tanny(args.tanny, path)
            if got == want:
                tally["same" + (" (no diagnostic)" if not want else "")] += 1
                continue
            bad += 1
            if isinstance(got, str):
                why = f"tanny {got}"
            else:
                why = "; ".join([f"only temporal-typing: {sorted(want - got)}"] * bool(want - got)
                                + [f"only tanny: {sorted(got - want)}"] * bool(got - want))
            for code in {c for _, _, c, _ in want ^ got} if not isinstance(got, str) else {"crash"}:
                tally[f"differ: {code}"] += 1
            OUT.mkdir(parents=True, exist_ok=True)
            saved = OUT / f"frontend-{args.seed}-{i}.py"
            saved.write_text(text + "\n# from " + str(original.relative_to(ROOT) if original.is_relative_to(ROOT) else "generate.py")
                             + "\n# " + why.replace("\n", "\n# ") + "\n")
            if args.verbose:
                print(f"DIFF {saved.relative_to(ROOT)}: {why[:400]}", flush=True)
    for k, n in sorted(tally.items(), key=lambda kv: -kv[1]):
        print(f"{n:6d}  {k}")
    print(f"{args.runs} files, {bad} differ")
    return 1 if bad else 0


def finishes(exe: str, path: Path) -> bool:
    try:
        subprocess.run([exe, "check", "--json", str(path)], capture_output=True, timeout=TIMEOUT, cwd=path.parent)
        return True
    except subprocess.TimeoutExpired:
        return False


def crash(args) -> int:
    rng = random.Random(args.seed)
    files = [f for f in corpus() if "Model(" in f.read_text()]
    tally: Counter[str] = Counter()
    bad = 0
    endless: dict[Path, bool] = {}  # an original with no verdict in time: alone, a file may be unbounded
    with tempfile.TemporaryDirectory() as tmp:
        for i in range(args.runs):
            original = rng.choice(files)
            text = mutate(original.read_text(), random.Random(rng.getrandbits(64)))
            path = staged(Path(tmp), original, text)
            try:
                run = subprocess.run([args.tanny, "check", "--json", str(path)], capture_output=True, text=True,
                                     timeout=TIMEOUT, cwd=path.parent)
            except subprocess.TimeoutExpired:
                if original not in endless:
                    endless[original] = not finishes(args.tanny, staged(Path(tmp), original, original.read_text()))
                if endless[original]:
                    tally["no verdict, nor of the original"] += 1
                    continue
                why = f"no verdict in {TIMEOUT}s"
            else:
                why = None
                if run.returncode not in (0, 1, 2):
                    why = f"exit {run.returncode}: {run.stderr[-1500:]}"
                else:
                    for v in json.loads(run.stdout)["verdicts"]:
                        tally[v["verdict"] + (" " + v["kind"] if v["verdict"] == "ERROR" else "")] += 1
                        if v["kind"] == "internal":
                            why = f"{v['model']}: {v['detail'][:600]}"
            if why is None:
                continue
            bad += 1
            OUT.mkdir(parents=True, exist_ok=True)
            saved = OUT / f"crash-{args.seed}-{i}.py"
            saved.write_text(text + "\n# from " + str(original.relative_to(ROOT)) + "\n# " + why.replace("\n", "\n# ") + "\n")
            if args.verbose:
                print(f"CRASH {saved.relative_to(ROOT)}: {why[:300]}", flush=True)
    for k, n in sorted(tally.items(), key=lambda kv: -kv[1]):
        print(f"{n:6d}  {k}")
    print(f"{args.runs} mutants, {bad} crash or give an internal error")
    return 1 if bad else 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["diff", "frontend", "crash", "replay"])
    parser.add_argument("tanny")
    parser.add_argument("files", nargs="*")
    parser.add_argument("--runs", type=int, default=200)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("-v", "--verbose", action="store_true")
    args = parser.parse_args()
    args.tanny = str(Path(args.tanny).resolve())
    return {"diff": diff, "frontend": frontend, "crash": crash, "replay": replay}[args.mode](args)


if __name__ == "__main__":
    sys.exit(main())

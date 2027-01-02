"""Fuzz tanny against what Python means.

    python3 tests/fuzz.py diff TANNY [--runs N] [--seed S]
    python3 tests/fuzz.py frontend TANNY [--runs N] [--seed S]
    python3 tests/fuzz.py crash TANNY [--runs N] [--seed S]
    python3 tests/fuzz.py replay TANNY FILE...
    python3 tests/fuzz.py matrix TANNY
    python3 tests/fuzz.py tlc TANNY --tlc "TLC CMD" [FILE...] [--runs N] [--seed S]

`diff` checks random specifications (tests/generate.py) with tanny and with
the reference checker (tests/reference.py), which runs the Python, and
they must agree: a PASS on as many distinct states; a FAIL of a kind, name
and trace length the reference finds in the first round of its search
that finds any; an ERROR of the same code. tanny may refuse what the
reference checks (an ERROR a user can read), never give an internal error
or another verdict.

`matrix` judges each case of tests/matrix.py as `diff` does: every
operation tanny translates, on every kind of value it may meet.

`frontend` reads files with tanny and with temporal-typing's front-end,
the reference of checker.md §1: the suite's files, the front-end's own
fixtures, mutants of them, and random specifications. tanny reads a body
as it translates the model, and stops at its first error, so they agree by
model: one the front-end refuses, tanny refuses with one of its errors, by
line and code; one it does not, tanny refuses only as `unsupported`, a
subset of Python the checker may narrow. Besides, the errors tanny's own
front-end gives are the front-end's, and its warnings the same.

`crash` mutates the suite's and examples' files and checks them: tanny
must exit 0, 1 or 2 within its time, never panic, and never give an
internal error.

`tlc` checks each model of FILE, then the random specifications `diff`
checks with the same seed, with tanny and with TLC on tanny's own
translation (`tanny translate`), so that Manyan is checked by another model
checker: a PASS on as many distinct states; a FAIL of the same kind
(deadlock, a tagged Assert's kind, or another violation) at a trace as long.
tanny's refusals are not compared, nor a Cover, which TLC does not check,
nor the models of `TLC_KNOWN`.

Each case that fails is written to .obj/fuzz/, with what differed;
`replay` judges such files again, as `diff` would.
"""

from __future__ import annotations

import argparse
import contextlib
import json
import os
import random
import re
import resource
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
TLC_TIMEOUT = 600  # TLC with one worker, a JVM started for each case
READ_TIMEOUT = 10  # what temporal-typing's front-end reads in well under a second
REFERENCE_BYTES = 3 << 30  # what one case's reference may address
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


# a FAIL whose trace is a behavior of the model, every state of it
BEHAVIORS = {"invariant", "deadlock", "property", "action-invariant", "refinement"}
# a FAIL of a step itself, which --trace reports from a state of the trace
STEPS = {"runtime", "assertion", "conformance", "precondition", "contract"}


def validated(exe: str, path: Path, model: str, got: dict, tally: Counter[str]) -> str | None:
    """None where ``tanny check --trace`` finds the states of tanny's own
    FAIL a behavior of the model, or refuses a step from one of them as
    unsupported, else what it found."""
    states = [s["state"] for s in got["steps"]]
    with tempfile.TemporaryDirectory() as tmp:
        trace = Path(tmp) / "trace.ndjson"
        trace.write_text("".join(json.dumps(s) + "\n" for s in states))
        run = subprocess.run([exe, "check", "--json", "-m", model, "--trace", str(trace), str(path)],
                             capture_output=True, text=True, timeout=TIMEOUT, cwd=path.parent)
    vs = json.loads(run.stdout)["verdicts"] if run.returncode in (0, 1, 2) and run.stdout.strip() else []
    if vs and vs[0]["verdict"] == "PASS":
        tally["trace validated"] += 1
        return None
    # Manyan takes every step from each state of the trace it matches: one
    # off the trace may fail, which the check, stopping at its FAIL, did not
    # take; its trace is then the trace's first states, the last the one it leaves
    if vs and vs[0]["verdict"] == "FAIL" and vs[0].get("kind") in STEPS:
        on = [s["state"] for s in vs[0].get("steps", [])]
        if on and on == states[:len(on)]:
            tally["trace validated"] += 1
            return None
    # a step off the trace may also go past what tanny supports, a refusal
    # as compare takes one; an ERROR of any other kind still differs
    if vs and vs[0]["verdict"] == "ERROR" and vs[0].get("kind") == "unsupported":
        tally["trace refused: unsupported"] += 1
        return None
    found = f"{vs[0]['verdict']} {vs[0].get('kind')}: {vs[0]['detail']}" if vs else f"exit {run.returncode}: {run.stderr[-600:]}"
    return f"tanny's FAIL {got.get('kind')} trace is no behavior of the model by --trace: {found[:600]}"


@contextlib.contextmanager
def capped():
    """A case whose values grow without end raises MemoryError here, instead of
    taking the machine with it. Linux only: macOS has no such limit."""
    if sys.platform != "linux":
        yield
        return
    soft, hard = resource.getrlimit(resource.RLIMIT_AS)
    resource.setrlimit(resource.RLIMIT_AS, (REFERENCE_BYTES, hard))
    try:
        yield
    finally:
        resource.setrlimit(resource.RLIMIT_AS, (soft, hard))  # tanny is not capped


def judge(exe: str, path: Path, tally: Counter[str], model: str = "model") -> str | None:
    """What differs between tanny and the reference on ``path``, if anything;
    and, of a FAIL, whether its trace is a behavior of the model."""
    try:
        with capped():
            ref = reference.check(path, model)
    except reference.Skip as s:
        tally[f"skipped: {s}"] += 1
        return None
    except MemoryError:
        tally["skipped: out of memory"] += 1
        return None
    got = tanny(exe, path, model)
    why = compare(ref, got)
    if why is None and got["verdict"] == "FAIL" and got.get("kind") in BEHAVIORS and got.get("steps"):
        why = validated(exe, path, model, got, tally)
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


def one(exe: str, src: str) -> tuple[str | None, Counter[str]]:
    tally: Counter[str] = Counter()
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "case.py"
        path.write_text(src)
        return judge(exe, path, tally), tally


def judged(args, cases: list[tuple[str, str]]) -> int:
    """Judges each case, a name and a source, on as many processes as there
    are cores; one that differs is saved as .obj/fuzz/NAME.py."""
    import concurrent.futures
    import itertools

    tally: Counter[str] = Counter()
    bad = 0
    with concurrent.futures.ProcessPoolExecutor() as pool:
        results = pool.map(one, itertools.repeat(args.tanny), [src for _, src in cases], chunksize=4)
        for (name, src), (why, t) in zip(cases, results):
            tally += t
            if why is None:
                continue
            bad += 1
            OUT.mkdir(parents=True, exist_ok=True)
            saved = OUT / f"{name}.py"
            saved.write_text(src + "\n# " + why.replace("\n", "\n# ") + "\n")
            if args.verbose:
                print(f"DIFF {saved.relative_to(ROOT)}: {why[:300]}", flush=True)
    return report(tally, len(cases), bad)


def diff(args) -> int:
    rng = random.Random(args.seed)
    return judged(args, [(f"diff-{args.seed}-{i}", generate.spec(random.Random(rng.getrandbits(64)))) for i in range(args.runs)])


def matrix(args) -> int:
    import matrix as m

    return judged(args, [(f"matrix-{i}", f"# {name}\n{src}") for i, (name, src) in enumerate(m.cases())])


def shared(exe: str, case: tuple[str, str]) -> tuple[str, str]:
    """A sharing case's name and how tanny's verdict compares with Python's."""
    import sharing as s

    name, src = case
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "case.py"
        path.write_text(src)
        got = tanny(exe, path, "model")
        try:
            real = s.python(src)
        except Exception as e:  # a case Python cannot run either
            real = type(e).__name__
    if got["verdict"] == "ERROR":
        return name, f"refused: {got['kind']}"
    return name, f"agree: {real}" if got["verdict"] == real else f"DIFF tanny {got['verdict']}, Python {real}"


def sharing(args) -> int:
    import concurrent.futures
    import itertools

    import sharing as s

    cases = list(s.cases())
    with concurrent.futures.ProcessPoolExecutor() as pool:
        results = list(pool.map(shared, itertools.repeat(args.tanny), cases, chunksize=4))
    differ = [(n, w) for n, w in results if w.startswith("DIFF")]
    if args.verbose:
        for n, w in differ:
            print(f"{w}: {n}")
    return report(Counter(w for _, w in results), len(cases), len(differ))


def models(path: Path) -> list[str]:
    """The names a file binds to a ``Model(...)``, or the name of a Blood package."""
    import ast

    if path.is_dir():
        return re.findall(r'name:\s*"([^"]+)"', (path / "package.blood").read_text())[:1]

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


Diagnostic = tuple[str, int, str, str]  # file, line, code, severity


def diagnostics_python(path: Path) -> tuple[set[Diagnostic], dict[str, tuple[set[Diagnostic], set[Diagnostic]]]]:
    """The front-end's diagnostics, and each model's errors and warnings."""
    program = load([str(path)])
    mark = lambda d: (Path(d.location.path).name, d.location.line, d.code, d.severity)  # noqa: E731
    models = {
        m.name: ({mark(d) for d in program.errors_of(m)}, {mark(d) for d in program.diagnostics_of(m) if d.severity == "warning"})
        for m in program.models
    }
    return {mark(d) for d in program.diagnostics}, models


def refusal_tanny(exe: str, path: Path, model: str) -> Diagnostic | str | None:
    """The error tanny refuses ``model`` with, None if it translates it, or what went wrong."""
    try:
        run = subprocess.run([exe, "translate", str(path), model], capture_output=True, text=True,
                             timeout=READ_TIMEOUT, cwd=path.parent)
    except subprocess.TimeoutExpired:
        return f"no translation in {READ_TIMEOUT}s"
    if run.returncode == 0:
        return None
    first = run.stderr.strip().splitlines()[0] if run.returncode == 2 and run.stderr.strip() else ""
    loc, _, rest = first.partition(": ")
    parts = loc.split(":")
    if len(parts) < 2 or not parts[1].isdigit() or not rest:
        return f"exit {run.returncode}: {run.stderr[-1000:]}"
    return (Path(parts[0]).name, int(parts[1]), rest.split(" ", 1)[0], "error")


def disagree(exe: str, path: Path) -> list[str]:
    """How tanny and the front-end disagree on ``path``: nothing, if they agree."""
    if "temporal_typing" not in path.read_text():
        return []  # tanny reads it as code, which the front-end does not
    want, models = diagnostics_python(path)
    got = diagnostics_tanny(exe, path)
    if isinstance(got, str):
        return [f"tanny {got}"]
    out = []
    errors = {d for d in got if d[3] == "error" and d[2] != "unsupported"}
    if errors - want:
        out.append(f"only tanny: {sorted(errors - want)}")
    moot: set[Diagnostic] = set()  # a model tanny refuses: what it warns of it need not
    for name, (refused, warnings) in sorted(models.items()):
        r = refusal_tanny(exe, path, name)
        if isinstance(r, str):
            out.append(f"{name}: tanny {r}")
            continue
        if r is not None:
            moot |= warnings
        if refused and r not in refused and (r is None or r[2] != "unsupported"):
            out.append(f"{name}: refused by {sorted(refused)}, tanny {'translates it' if r is None else r}")
        elif not refused and r is not None and r[2] != "unsupported":
            out.append(f"{name}: tanny refuses it, {r}; temporal-typing does not")
    # unread-body is tanny's to find where it translates a call, as never-taken
    # where it checks: no diagnostic of the file's says it
    warn = lambda ds: {d for d in ds if d[3] == "warning" and d[2] != "unread-body"} - moot  # noqa: E731
    if warn(got) != warn(want):
        out.append(f"warnings: tanny {sorted(warn(got))}, temporal-typing {sorted(warn(want))}")
    return out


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
        severity = "warning" if code in ("unannotated-mutator", "symmetry-dropped", "unused-domain", "unread-body") else "error"
        out.add((Path(file).name, int(line), code, severity))
    return out


def frontend(args) -> int:
    rng = random.Random(args.seed)
    files = corpus()
    tally: Counter[str] = Counter()
    bad = 0
    with tempfile.TemporaryDirectory() as tmp:
        for i in range(len(files) + args.runs):  # each file as it is, then mutants and random ones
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
            differ = disagree(args.tanny, path)
            if not differ:
                tally["agree"] += 1
                continue
            bad += 1
            why = "\n".join(differ)
            for d in differ:
                tally[f"differ: {d.split(':', 1)[0] if d.startswith(('only', 'warnings')) else d.split(', ', 1)[0].split(': ', 1)[-1][:40]}"] += 1
            OUT.mkdir(parents=True, exist_ok=True)
            saved = OUT / f"frontend-{args.seed}-{i}.py"
            saved.write_text(text + "\n# from " + str(original.relative_to(ROOT) if original.is_relative_to(ROOT) else "generate.py")
                             + "\n# " + why.replace("\n", "\n# ") + "\n")
            if args.verbose:
                print(f"DIFF {saved.relative_to(ROOT)}: {why[:400]}", flush=True)
    for k, n in sorted(tally.items(), key=lambda kv: -kv[1]):
        print(f"{n:6d}  {k}")
    print(f"{len(files) + args.runs} files, {bad} differ")
    return 1 if bad else 0


def finishes(exe: str, path: Path) -> bool:
    try:
        subprocess.run([exe, "check", "--json", str(path)], capture_output=True, timeout=TIMEOUT, cwd=path.parent)
        return True
    except subprocess.TimeoutExpired:
        return False


ENDLESS: dict[Path, bool] = {}  # an original with no verdict in time: alone, a file may be unbounded


def crashes(exe: str, original: Path, text: str) -> tuple[str | None, Counter[str]]:
    """Why tanny fails on a mutant of ``original``, if it does."""
    tally: Counter[str] = Counter()
    with tempfile.TemporaryDirectory() as tmp:
        path = staged(Path(tmp), original, text)

        def check(*flags: str) -> subprocess.CompletedProcess[str]:
            command = [exe, "check", "--json", "--memory", "2G", *flags, str(path)]
            return subprocess.run(command, capture_output=True, text=True, timeout=TIMEOUT, cwd=path.parent)

        try:
            try:
                run = check()
            except subprocess.TimeoutExpired:
                # a mutant may have lost its bound: a number of random
                # behaviors, unlike every state, ends all the same
                run = check("--simulate", "100", "--seed", "1")
                tally["no verdict in time, simulated"] += 1
        except subprocess.TimeoutExpired:
            if original not in ENDLESS:
                ENDLESS[original] = not finishes(exe, staged(Path(tmp) / "original", original, original.read_text()))
            if ENDLESS[original]:
                tally["no verdict, nor of the original"] += 1
                return None, tally
            return f"no verdict in {TIMEOUT}s", tally
    if run.returncode not in (0, 1, 2):
        return f"exit {run.returncode}: {run.stderr[-1500:]}", tally
    why = None
    for v in json.loads(run.stdout)["verdicts"]:
        tally[v["verdict"] + (" " + v["kind"] if v["verdict"] == "ERROR" else "")] += 1
        if v["kind"] == "internal":
            why = f"{v['model']}: {v['detail'][:600]}"
    return why, tally


def crash(args) -> int:
    import concurrent.futures

    rng = random.Random(args.seed)
    files = [f for f in corpus() if "Model(" in f.read_text()]
    cases = []
    for _ in range(args.runs):
        original = rng.choice(files)
        cases.append((original, mutate(original.read_text(), random.Random(rng.getrandbits(64)))))
    tally: Counter[str] = Counter()
    bad = 0
    with concurrent.futures.ProcessPoolExecutor() as pool:
        results = pool.map(crashes, [args.tanny] * len(cases), *zip(*cases), chunksize=4)
        for i, ((original, text), (why, t)) in enumerate(zip(cases, results)):
            tally += t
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


# the files of `tanny translate`'s output, each after its `\* NAME` line
MODULES = re.compile(r"^\\\* (\S+)\n(.*?)(?=^\\\* \S+\n|\Z)", re.M | re.S)
# the last report, not a progress line ("1,371 distinct states found")
COUNTS = re.compile(r"^\d+ states generated, (\d+) distinct states found", re.M)
# kinds a Liveness counterexample is: a lasso TLC and Manyan may close at another state
LASSOS = {"property", "refinement"}
# each model whose verdict TLC on `tanny translate` cannot be compared with, and why
TLC_KNOWN = {
    "by_contract.py::contract_first": "the contract by_contract checks first fails; tanny translate gives the model's translation",
    "covers.py::raising": "the Cover raises; TLC is given no Cover",
    "predicates.py::truthy": "TLC finds <>TRUE, Property(lambda s: eventually(1)), violated: TLC 1.7.4's bug",
}


def tlc_verdict(exe: str, tlc: str, path: Path, model: str, deadlock: bool) -> tuple[str, str, int | None]:
    """TLC's verdict on tanny's translation of ``model``: PASS and its
    distinct states; FAIL, its kind (``deadlock``, the kind of a tagged
    Assert, or ``violated``) and its trace's length, None where TLC shows
    none (an error in a constraint); or ERROR and what TLC said."""
    text = subprocess.run([exe, "translate", str(path), model], capture_output=True, text=True,
                          timeout=TIMEOUT, cwd=path.parent, check=True).stdout
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        (d / "Py.tla").write_text((ROOT / "crates/tanny-translate/src/Py.tla").read_text())
        (d / "Ir.tla").write_text((ROOT / "crates/tanny-ir/src/Ir.tla").read_text())
        for name, body in MODULES.findall(text):
            (d / name).write_text(body)
        flags = ["-workers", "1", "-metadir", str(d / "tlc")] + ([] if deadlock else ["-deadlock"])
        # TLC writes its standard modules to java.io.tmpdir: one each, as TLCs run at once
        env = {**os.environ, "JAVA_TOOL_OPTIONS": f"-Djava.io.tmpdir={d}"}
        out = subprocess.run(tlc.split() + flags + ["-config", "Main.cfg", "Main.tla"], capture_output=True, text=True,
                             timeout=TLC_TIMEOUT, cwd=d, env=env).stdout
    n = COUNTS.search(out)
    if "No error has been found" in out and n:
        return "PASS", "", int(n.group(1))
    tag = re.search(r'"tanny\|([^|"]+)', out)
    kind = (tag.group(1) if tag else "deadlock" if "Deadlock reached" in out
            else "violated" if re.search(r"is violated|were violated|Assumption line .* is false", out) else None)
    if kind is None:
        return "ERROR", out[-1500:], 0
    length = 1 if "by the initial state" in out else len(re.findall(r"^State \d+:", out, re.M))
    return "FAIL", kind, length or None


def against_tlc(exe: str, tlc: str, path: Path, model: str) -> tuple[str | None, Counter[str]]:
    """What differs between tanny's verdict on ``model`` and TLC's on tanny's translation of it."""
    tally: Counter[str] = Counter()
    got = tanny(exe, path, model)
    v, kind = got["verdict"], got.get("kind")
    if v == "ERROR" and kind == "internal" or v in ("CRASH", "NONE"):
        return f"tanny {v} {kind}: {got.get('detail', '')[:600]}", tally
    if v == "ERROR" or kind == "cover":
        tally[f"not compared: {v} {kind}"] += 1
        return None, tally
    if f"{path.name}::{model}" in TLC_KNOWN:
        tally["not compared: TLC_KNOWN"] += 1
        return None, tally
    deadlock = got["checked"]["check_deadlock"] if v == "PASS" else kind == "deadlock"
    try:
        tv, tkind, n = tlc_verdict(exe, tlc, path, model, deadlock)
    except subprocess.TimeoutExpired:
        tally[f"not compared: no verdict from TLC in {TLC_TIMEOUT}s"] += 1
        return None, tally
    if v == "PASS":
        states = int(got["detail"].split(" states")[0])
        if tv == "PASS" and n == states:
            tally["agree: PASS"] += 1
            return None, tally
        return f"tanny PASS on {states} states, TLC {tv} {tkind} {n}", tally
    length = len(got["trace"])
    same = tv == "FAIL" and (tkind == kind if tkind != "violated" else kind not in ("deadlock", "runtime", "conformance"))
    if same and (n in (length, None) or kind in LASSOS):
        tally[f"agree: FAIL {kind}"] += 1
        return None, tally
    return f"tanny FAIL {kind} {got.get('name')} at trace length {length}, TLC {tv} {tkind} at {n}", tally


def tlc(args) -> int:
    import concurrent.futures
    import itertools

    rng = random.Random(args.seed)
    tally: Counter[str] = Counter()
    bad = 0
    with tempfile.TemporaryDirectory() as tmp:
        cases = [(Path(f).resolve(), m) for f in args.files for m in models(Path(f))]
        for i in range(args.runs):
            path = Path(tmp) / f"tlc-{args.seed}-{i}.py"
            path.write_text(generate.spec(random.Random(rng.getrandbits(64))))
            cases.append((path, "model"))
        with concurrent.futures.ProcessPoolExecutor() as pool:
            results = pool.map(against_tlc, itertools.repeat(args.tanny), itertools.repeat(args.tlc), *zip(*cases))
            for (path, model), (why, t) in zip(cases, results):
                tally += t
                if why is None:
                    continue
                bad += 1
                if path.is_relative_to(ROOT):
                    where = path.relative_to(ROOT)
                else:  # a random specification, kept to check again
                    OUT.mkdir(parents=True, exist_ok=True)
                    where = (OUT / path.name).relative_to(ROOT)
                    (ROOT / where).write_text(path.read_text() + "\n# " + why.replace("\n", "\n# ") + "\n")
                print(f"DIFF {where}::{model}: {why[:300]}", flush=True)
    return report(tally, len(cases), bad)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["diff", "frontend", "crash", "replay", "matrix", "sharing", "tlc"])
    parser.add_argument("tanny")
    parser.add_argument("files", nargs="*")
    parser.add_argument("--runs", type=int, default=200)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("-v", "--verbose", action="store_true")
    parser.add_argument("--tlc", help="TLC's command line, for tlc")
    args = parser.parse_args()
    args.tanny = str(Path(args.tanny).resolve())
    return {"diff": diff, "frontend": frontend, "crash": crash, "replay": replay, "matrix": matrix, "sharing": sharing, "tlc": tlc}[args.mode](args)


if __name__ == "__main__":
    sys.exit(main())

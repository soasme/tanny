"""Check the TLA+ models of tanny's logic, and that they find bugs planted in it.

    python3 tests/tla/check.py MANYAN [--tlc "TLC CMD"]

The models are each MCNAME.tla here, with MCNAME.cfg, and MCPy.tla, which
py_cases.py writes from Python's values. Manyan, and TLC when given, must
check each with no error and the same number of distinct states. Then each
mutant below, a bug tanny could have, changes one line of a model or of
Py.tla, and Manyan must find it: report an error that is no parse error.
"""

import argparse
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
PY = ROOT / "crates/tanny-translate/src/Py.tla"

# (file, name, old, new): the bug, as the text it puts in place of old
MUTANTS = [
    ("Lowering.tla", "a statement after a return still runs",
     'IF guarded THEN (IF r.o # "go" THEN r ELSE Stmt(b[i], r))', "IF FALSE THEN r"),
    ("Lowering.tla", "an if is not taken to stop the body",
     'MayStop(s) == s.k # "inc"', 'MayStop(s) == s.k \\notin {"inc", "if"}'),
    ("Lowering.tla", "break turns again",
     'IF r.o = "brk" THEN [r EXCEPT !.o = "go"]', 'IF r.o = "brk" THEN again([r EXCEPT !.o = "go"])'),
    ("Lowering.tla", "continue leaves the loop",
     'ELSE IF r.o \\in {"go", "cnt"} THEN', 'ELSE IF r.o = "cnt" THEN [r EXCEPT !.o = "go"] ELSE IF r.o = "go" THEN'),
    ("Lowering.tla", "for takes one turn too few", 'i > 2 THEN w', "i > 1 THEN w"),
    ("Lowering.tla", "a while loop is given up too soon", "Turns == 4", "Turns == 1"),
    ("ByContract.tla", "a choice the postcondition does not allow is a result",
     "ELSE IF c \\in R THEN c ELSE CHOOSE x \\in D : x \\in R", "ELSE c"),
    ("ByContract.tla", "a call no value satisfies gives none", 'ELSE IF ~\\E x \\in D : x \\in R THEN "contract"', ""),
    ("ByContract.tla", "a call of an empty domain is no step", 'Choices(D) == IF D = {} THEN {"none"} ELSE D', "Choices(D) == D"),
    ("Py.tla", "% is TLA+'s", "PyMod(a, b) == a - b * PyDiv(a, b)", "PyMod(a, b) == a % b"),
    ("Py.tla", "// rounds toward zero", "ELSE IF b > 0 THEN a \\div b ELSE (-a) \\div (-b)",
     "ELSE IF b > 0 THEN a \\div b ELSE -(a \\div (-b))"),
    ("Py.tla", "0 ** 0 is TLA+'s", "IF n = 0 THEN Strict(x, 1) ELSE x ^ n", "x ^ n"),
    ("Py.tla", "a slice counts from 1", "ELSE SubSeq(s, a + 1, b)", "ELSE SubSeq(s, a, b)"),
    ("Py.tla", "a negative slice bound is not clamped", "IF i < 0 THEN PyMax2(i + n, 0)", "IF i < 0 THEN i + n"),
    ("Py.tla", "a range with a step overshoots", "PyMax2(PyDiv(b - a + c - 1, c), 0)", "PyMax2(PyDiv(b - a + c, c), 0)"),
    ("Py.tla", "index finds the last",
     "PyIndex(s, x) == IF PyIn(x, s) THEN (CHOOSE k \\in 1..Len(s) : s[k] = x /\\ \\A j \\in 1..k - 1 : s[j] /= x) - 1",
     "PyIndex(s, x) == IF PyIn(x, s) THEN (CHOOSE k \\in 1..Len(s) : s[k] = x /\\ \\A j \\in k + 1..Len(s) : s[j] /= x) - 1"),
    ("Py.tla", "list.remove removes the last",
     "PySeqRemove(s, x) == IF PyIn(x, s) THEN LET k == CHOOSE k \\in 1..Len(s) : s[k] = x /\\ \\A j \\in 1..k - 1 : s[j] /= x",
     "PySeqRemove(s, x) == IF PyIn(x, s) THEN LET k == CHOOSE k \\in 1..Len(s) : s[k] = x /\\ \\A j \\in k + 1..Len(s) : s[j] /= x"),
    ("Py.tla", "None is tested as falsy", 'IN IF x = None THEN PyFail("an operation on None")', 'IN IF x = 0 THEN PyFail("an operation on None")'),
    ("Py.tla", "a dict's values lose their repeats", "PyBag(d) == LET ks == PyListed(DOMAIN d) IN [i \\in 1..Len(ks) |-> d[ks[i]]]",
     "PyBag(d) == PyListed(PyValues(d))"),
    ("Py.tla", "dict.update keeps the old value", "PyPut(d, k, v) == (k :> v) @@ d", "PyPut(d, k, v) == d @@ (k :> v)"),
    ("Py.tla", "enumerate counts from 1", "PyEnumerate(s) == [k \\in 1..Len(s) |-> <<k - 1, s[k]>>]",
     "PyEnumerate(s) == [k \\in 1..Len(s) |-> <<k, s[k]>>]"),
    ("Py.tla", "zip takes the longer length", "PyZip(a, b) == [k \\in 1..PyMin2(Len(a), Len(b)) |-> <<a[k], b[k]>>]",
     "PyZip(a, b) == [k \\in 1..PyMax2(Len(a), Len(b)) |-> <<a[k], b[k]>>]"),
    ("Py.tla", "concat drops the tail", "PyConcat(ss) == IF ss = <<>> THEN <<>> ELSE Head(ss) \\o PyConcat(Tail(ss))",
     "PyConcat(ss) == IF ss = <<>> THEN <<>> ELSE Head(ss)"),
]

# the last report, not a progress line ("1,371 distinct states found")
COUNTS = re.compile(r"^\d+ states generated, (\d+) distinct states found", re.M)


def stage(directory: Path, replace: tuple[str, str, str] | None = None) -> None:
    for p in [*HERE.glob("*.tla"), *HERE.glob("*.cfg"), PY]:
        shutil.copy(p, directory)
    subprocess.run([sys.executable, str(HERE / "py_cases.py"), str(directory)], check=True, capture_output=True)
    if replace:
        file, old, new = replace
        text = (directory / file).read_text()
        if text.count(old) != 1:
            raise SystemExit(f"mutant of {file}: {old!r} is not there once")
        (directory / file).write_text(text.replace(old, new))


def run(command: list[str], directory: Path, model: str) -> tuple[bool, str]:
    done = subprocess.run(command + ["-config", f"{model}.cfg", f"{model}.tla"], cwd=directory,
                          capture_output=True, text=True)
    out = done.stdout + done.stderr
    return done.returncode == 0 and "No error has been found" in out, out


def models(directory: Path) -> list[str]:
    return sorted(p.stem for p in directory.glob("MC*.tla"))


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("manyan", nargs="?")
    ap.add_argument("--tlc")
    args = ap.parse_args()
    if args.manyan:
        manyan = [str(Path(args.manyan).resolve())]
    else:
        import manyan as _manyan
        manyan = [str(_manyan.find_manyan_bin())]
    bad = 0
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        stage(d)
        for m in models(d):
            ok, out = run(manyan, d, m)
            n = COUNTS.search(out)
            line = f"{m}: Manyan {'ok' if ok else 'FAILS'}, {n.group(1) if n else '?'} states"
            if args.tlc:
                tok, tout = run(args.tlc.split() + ["-workers", "1", "-metadir", str(d / "tlc")], d, m)
                tn = COUNTS.search(tout)
                same = tok == ok and tn and n and tn.group(1) == n.group(1)
                line += f"; TLC {'agrees' if same else 'DISAGREES'}"
                ok = ok and same
            print(line)
            if not ok:
                bad += 1
                print(out[-1500:])
    for file, name, old, new in MUTANTS:
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            stage(d, (file, old, new))
            outs = {m: run(manyan, d, m) for m in models(d)}
            found = [m for m, (ok, _) in outs.items() if not ok]
            parses = not any("Parse Error" in out or "Semantic errors" in out for _, out in outs.values())
            if not found or not parses:
                bad += 1
            print(f"mutant {file}: {name}: {'does not parse' if not parses else 'found by ' + ', '.join(found) if found else 'NOT FOUND'}")
    print(f"{len(MUTANTS)} mutants; {bad} failures")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())

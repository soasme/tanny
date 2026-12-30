"""Write MCPy.tla: Py.tla's operators against Python's values for them.

    python3 tests/tla/py_cases.py DIR

Python computes each operator's value over small domains, every argument
of each: the model holds one state per case, and its invariant is that
Py.tla gives Python's value. Arguments Python raises at are left out;
tests/regress and the fuzzer check those fail.
"""

import itertools
import sys
from pathlib import Path


def tla(v) -> str:
    if v is None:
        return "None"
    if isinstance(v, bool):
        return "TRUE" if v else "FALSE"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, (tuple, list)):
        return "<<" + ", ".join(map(tla, v)) + ">>"
    if isinstance(v, (set, frozenset)):
        return "{" + ", ".join(map(tla, sorted(v))) + "}"
    if isinstance(v, dict):
        return "PyEmpty" if not v else "(" + " @@ ".join(f"{tla(k)} :> {tla(x)}" for k, x in sorted(v.items())) + ")"
    raise TypeError(v)


INTS = range(-4, 5)
SEQS = [s for n in range(4) for s in itertools.product((0, 1, 2), repeat=n)]
SETS = [frozenset(c) for n in range(4) for c in itertools.combinations((-2, 0, 1, 2), n)]
DICTS = [dict(zip(ks, vs)) for n in range(3) for ks in itertools.combinations((1, 2), n) for vs in itertools.product((0, 1), repeat=n)]


def py_slice(s, lo, hi):
    return s[lo:hi]


def py_ix(s, i):
    return s[i]


def py_index(s, x):
    return s.index(x)


def py_del(d, k):
    d = dict(d)
    del d[k]
    return d


def py_not_none(x):
    if x is None:
        raise TypeError("an operation on None")
    return x


def py_put(d, k, v):
    return {**d, k: v}


def py_remove(s, x):
    s = set(s)
    s.remove(x)
    return frozenset(s)


def py_seq_remove(s, x):
    xs = list(s)
    xs.remove(x)
    return tuple(xs)


# name, Python, arguments, and how the case applies it if not alone: each
# operator of Py.tla that gives a value
CASES = [
    ("PyNotNone", py_not_none, ((x,) for x in (None, -1, 0, 1))),
    ("PyDiv", lambda a, b: a // b, itertools.product(INTS, INTS)),
    ("PyMod", lambda a, b: a % b, itertools.product(INTS, INTS)),
    ("PyPow", lambda a, n: a**n, itertools.product(INTS, range(4))),
    ("PyAbs", abs, ((a,) for a in INTS)),
    ("PyMin2", min, itertools.product(INTS, INTS)),
    ("PyMax2", max, itertools.product(INTS, INTS)),
    ("PyIx", py_ix, itertools.product(SEQS, INTS)),
    ("PySetIx", lambda s, i, v: tuple(v if j == (i if i >= 0 else i + len(s)) else x for j, x in enumerate(s)) if -len(s) <= i < len(s) else s[len(s)],
     itertools.product(SEQS, INTS, (5,))),
    ("PySlice", py_slice, itertools.product(SEQS, range(-5, 6), range(-5, 6))),
    ("PyIn", lambda x, s: x in s, itertools.product((0, 1, 2, 3), SEQS)),
    ("PyCount", lambda s, x: s.count(x), itertools.product(SEQS, (0, 1, 3))),
    ("PyIndex", py_index, itertools.product(SEQS, (0, 1, 2))),
    ("PyRange", lambda a, b: tuple(range(a, b)), itertools.product(INTS, INTS)),
    ("PyRange3", lambda a, b, c: tuple(range(a, b, c)), itertools.product(INTS, INTS, range(-3, 4))),
    ("PyTimes", lambda s, n: s * n, itertools.product(SEQS, range(-1, 3))),
    ("PyPop", lambda s: s[:-1] if s else [].pop(), ((s,) for s in SEQS)),
    ("PyLast", lambda s: s[-1] if s else [].pop(), ((s,) for s in SEQS)),
    ("PySeqRemove", py_seq_remove, itertools.product(SEQS, (0, 1, 2))),
    ("PyReversed", lambda s: tuple(reversed(s)), ((s,) for s in SEQS)),
    ("PyEnumerate", lambda s: tuple(enumerate(s)), ((s,) for s in SEQS)),
    ("PyZip", lambda a, b: tuple(zip(a, b)), itertools.product(SEQS[:6], SEQS[:6])),
    ("PyConcat", lambda ss: tuple(x for s in ss for x in s), ((ss,) for ss in itertools.product(SEQS[:4], repeat=2))),
    ("PyElems", frozenset, ((s,) for s in SEQS)),
    ("PySum", sum, ((s,) for s in SEQS)),
    ("PySumSet", sum, ((s,) for s in SETS)),
    ("PyMinSet", min, ((s,) for s in SETS)),
    ("PyMaxSet", max, ((s,) for s in SETS)),
    ("PySorted", lambda s: tuple(sorted(s)), ((s,) for s in SETS)),
    ("PySortSeq", lambda s: tuple(sorted(s)), ((s,) for s in SEQS)),
    ("PyKey", lambda d, k: d[k], itertools.product(DICTS, (1, 2))),
    ("PyGet", lambda d, k, x: d.get(k, x), itertools.product(DICTS, (1, 2), (7,))),
    ("PyPut", py_put, itertools.product(DICTS, (1, 2), (0, 1))),
    ("PyDel", py_del, itertools.product(DICTS, (1, 2))),
    ("PyValues", lambda d: frozenset(d.values()), ((d,) for d in DICTS)),
    # in no order of meaning: sorted, each value as often as it is one
    ("PyBag", lambda d: tuple(sorted(d.values())), ((d,) for d in DICTS), "PySortSeq({})"),
    ("PyItems", lambda d: frozenset(d.items()), ((d,) for d in DICTS)),
    ("PyDiscard", lambda s, x: s - {x}, itertools.product(SETS, (0, 3))),
    ("PyRemove", py_remove, itertools.product(SETS, (0, 3))),
]


def main(out: Path) -> int:
    rows, apply = [], []
    for name, f, domain, *wrap in CASES:
        domain = list(domain)
        call = f'{name}({", ".join(f"a[{i + 1}]" for i in range(len(domain[0])))})'
        apply.append(f'    [] op = "{name}" -> {wrap[0].format(call) if wrap else call}')
        for args in domain:
            try:
                value = f(*args)
            except (ArithmeticError, IndexError, KeyError, TypeError, ValueError):
                continue
            rows.append(f'<<"{name}", <<{", ".join(map(tla, args))}>>, {tla(value)}>>')
    out.mkdir(parents=True, exist_ok=True)
    (out / "MCPy.tla").write_text(
        "---------------------------------- MODULE MCPy ----------------------------------\n"
        "(* Written by tests/tla/py_cases.py: Py.tla's operators against Python's\n"
        "   values for them, one state a case. *)\n"
        "EXTENDS Py\n\n"
        "VARIABLE case\n\n"
        "Cases == {\n  " + ",\n  ".join(rows) + "}\n\n"
        "Value(op, a) ==\n  CASE FALSE -> 0\n" + "\n".join(apply) + "\n\n"
        "Init == case \\in Cases\n"
        "Next == UNCHANGED case\n\n"
        "Pythonic == Value(case[1], case[2]) = case[3]\n"
        "================================================================================\n")
    (out / "MCPy.cfg").write_text("INIT Init\nNEXT Next\nCONSTANTS None = None\n  Undef = Undef\nINVARIANT Pythonic\nCHECK_DEADLOCK FALSE\n")
    print(f"{len(rows)} cases of {len(CASES)} operators")
    return 0


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1])))

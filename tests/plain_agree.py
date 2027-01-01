#!/usr/bin/env python3
"""A module of tests/plain in Python and in TypeScript agree (docs/plain.md).

    python3 tests/plain_agree.py TANNY

Each of PAIRS, in tests/plain as `.py` and as `.ts`, is the same program
twice, without Temporal Typing. CPython and Node each run theirs by
themselves (as plain_reference.py and plain_reference.mjs do): their initial
state, the calls that change each state and the states reached must be
equal. Tanny's verdict, and for a PASS its states and the values of each
parameter, must be equal too; so must the refusal of an unbounded integer.
"""

from __future__ import annotations

import copy
import itertools
import json
import os
import subprocess
import sys
import typing
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PLAIN = ROOT / "tests" / "plain"
PAIRS = ["pool", "pool_guarded", "bounded_int", "guarded_int", "unbounded_int"]
FRONT_END = ROOT / "tests/temporal-typing/typescript/dist/src/cli.js"


def encode(v):
    """A value as plain_reference.mjs encodes it."""
    if v is None:
        return {"undefined": 1}
    if isinstance(v, (set, frozenset)):
        return {"set": sorted((encode(x) for x in v), key=json.dumps)}
    if isinstance(v, (list, tuple)):
        return {"seq": [encode(x) for x in v]}
    return v


def python_graph(path: Path) -> dict:
    """The initial state, and each state's calls that change it, as CPython runs the module."""
    source = path.read_text()
    calls = []
    namespace: dict = {}
    exec(compile(source, str(path), "exec"), namespace)
    for name, f in namespace.items():
        if callable(f) and getattr(f, "__module__", None) is None and not name.startswith("_") and hasattr(f, "__code__"):
            hints = typing.get_type_hints(f)
            domains = []
            for p in f.__code__.co_varnames[: f.__code__.co_argcount]:
                hint = hints.get(p)
                if typing.get_origin(hint) is typing.Literal:
                    domains.append(list(typing.get_args(hint)))
                elif hint is not None:
                    domains.append(sorted({x for v in namespace.values() if isinstance(v, (tuple, list, set)) for x in v if type(x) is hint}))
                else:
                    domains.append(sorted({x for v in namespace.values() if isinstance(v, (tuple, list, set)) for x in v}))
            calls += [(name, list(args)) for args in itertools.product(*domains)]

    def run(path_of_calls):
        ns: dict = {}
        exec(compile(source, str(path), "exec"), ns)
        for name, args in path_of_calls:
            ns[name](*args)
        state = {k: encode(v) for k, v in ns.items() if not k.startswith("__") and not callable(v) and not isinstance(v, type(typing))}
        return json.dumps(state, separators=(",", ":"))

    initial = run([])
    states = {initial: []}
    edges = {initial: []}
    level = [initial]
    while level:
        later = []
        for before in level:
            for call in calls:
                after = run(states[before] + [call])
                if after == before:
                    continue
                edges[before].append([call, after])
                if after not in states:
                    states[after] = states[before] + [call]
                    edges[after] = []
                    later.append(after)
        level = later
    return {"initial": initial, "states": list(states), "edges": [[k, v] for k, v in edges.items()]}


def node_graph(path: Path) -> dict:
    out = subprocess.run(["node", str(ROOT / "tests/plain_reference.mjs"), "graph", str(path)], capture_output=True, text=True, check=True)
    (graph,) = json.loads(out.stdout).values()
    return graph


def tanny(exe: str, path: Path) -> tuple:
    env = {**os.environ, "TANNY_TYPESCRIPT": str(FRONT_END)}
    out = subprocess.run([exe, "check", "--plain", "--json", str(path)], capture_output=True, text=True, env=env)
    verdict = json.loads(out.stdout)["verdicts"][0]
    checked = verdict.get("checked") or {}
    domains = {k: sorted(v.strip("'\"") for v in vs) for k, vs in checked.get("domains", {}).items()}
    return verdict["verdict"], verdict.get("kind"), checked.get("states"), domains


def normal(graph: dict) -> tuple:
    edges = sorted((k, sorted(json.dumps(e, sort_keys=True) for e in es)) for k, es in graph["edges"])
    return graph["initial"], sorted(graph["states"]), edges


def main() -> int:
    exe = str(Path(sys.argv[1]).resolve())
    bad = 0
    for name in PAIRS:
        py, ts = PLAIN / f"{name}.py", PLAIN / f"{name}.ts"
        in_python, in_typescript = tanny(exe, py), tanny(exe, ts)
        if in_python != in_typescript:
            bad += 1
            print(f"{name}: Tanny says {in_python} of Python, {in_typescript} of TypeScript")
        if in_python[0] == "PASS" and normal(python_graph(py)) != normal(node_graph(ts)):
            bad += 1
            print(f"{name}: CPython and Node find different initial states, calls or states")
    print(f"{len(PAIRS)} modules in both languages, {bad} differ")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())

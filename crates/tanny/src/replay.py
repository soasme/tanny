"""Run the program a FAIL was found in: `python3 replay.py FILE MODEL KIND LINE`,
with the calls, state names and the exceptions the trace names on stdin as JSON."""

import ast
import importlib.util
import json
import sys
import traceback

path, model, kind, line = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
job = json.load(sys.stdin)
spec = importlib.util.spec_from_file_location("replayed", path)
module = importlib.util.module_from_spec(spec)
sys.modules["replayed"] = module
spec.loader.exec_module(module)


def raised_at(line):
    """What the statement on `line` raises: `assert` an AssertionError, `raise E(...)` an E."""
    for node in ast.walk(ast.parse(open(path).read())):
        if getattr(node, "lineno", None) == int(line):
            if isinstance(node, ast.Assert):
                return ["AssertionError"]
            if isinstance(node, ast.Raise) and node.exc is not None:
                exc = node.exc.func if isinstance(node.exc, ast.Call) else node.exc
                return [exc.id] if isinstance(exc, ast.Name) else []
    return []


raised = raised_at(line) if kind == "assertion" and line else job["raised"]
target = getattr(module, model, None)
# a class is a model of its own: one object, called by its methods' names
self = target() if isinstance(target, type) else None
calls = vars(module) | ({n: getattr(self, n) for n in dir(self) if not n.startswith("_")} if self is not None else {})
names = vars(self) if self is not None else vars(module)


def read(n):
    n = n.replace("__", ".")
    return eval(n, {}, names) if self is not None else eval(n, names)


def state():
    return {n: repr(read(n)) for n in job["variables"]}


before = state()
print(f"replay {path}::{model}")
for i, call in enumerate(job["calls"], 1):
    try:
        eval(call, calls)
    except Exception as e:
        frame = [f for f in traceback.extract_tb(e.__traceback__) if f.filename == module.__file__][-1]
        print(f"  {i}. {call}: {type(e).__name__} {e}".rstrip())
        print(f"     {path}:{frame.lineno}: {frame.line}")
        if i < len(job["calls"]):
            print(f"not reproduced: {call} raised {type(e).__name__}")
            sys.exit(1)
        differs = []
        if raised and not {c.__name__ for c in type(e).__mro__} & set(raised):
            differs.append(f"the trace has {' or '.join(raised)}, the call raised {type(e).__name__}")
        if line and line != str(frame.lineno):
            differs.append(f"the trace has line {line}, the call raised at line {frame.lineno}")
        if differs:
            print(f"not reproduced: {'; '.join(differs)}")
            sys.exit(1)
        print(f"reproduced: {kind} at {path}:{frame.lineno}" + ("" if raised else "; the trace names no exception"))
        sys.exit(0)
    after = state()
    changed = ", ".join(f"{n}={v}" for n, v in after.items() if v != before[n]) or "unchanged"
    print(f"  {i}. {call}: {changed}")
    before = after
print(f"not reproduced: the {len(job['calls'])} calls raised nothing")
sys.exit(1)

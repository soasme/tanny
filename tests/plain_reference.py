#!/usr/bin/env python3
"""`tanny check --plain` against CPython (docs/plain.md).

    python3 tests/plain_reference.py TANNY [--runs N] [--seed S]

Each file of tests/plain/, then N random modules, is imported and explored
by CPython: every public function with every argument its hints give, from
every state reached. It reads none of Tanny's rules of what is state or an
action. Tanny's verdict must be CPython's, with its state count on a PASS
and its shortest trace's length on a FAIL, or an ERROR that refuses the
code.
"""

from __future__ import annotations

import argparse
import ast
import concurrent.futures
import copy
import dataclasses
import enum
import importlib
import inspect
import itertools
import json
import random
import re
import subprocess
import sys
import tempfile
import types
import typing
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REFUSALS = {"timeout", "memory", "unsupported", "missing-domain", "no-actions", "unknown-name", "bad-arity", "bad-write", "level-error"}
MAX_STATES = 2000
# the failures of a property
BROKEN = ("invariant", "action-invariant")


def domain(hint) -> list:
    if hint is bool:
        return [False, True]
    if hint is None or hint is type(None):
        return [None]
    if isinstance(hint, type) and issubclass(hint, enum.Enum):
        return list(hint)
    args = typing.get_args(hint)
    if typing.get_origin(hint) is typing.Literal:
        return list(args)
    if typing.get_origin(hint) in (typing.Union, types.UnionType):
        return [v for a in args for v in domain(a)]
    raise LookupError(hint)


MISSING = object()


def probed(hint, module: dict) -> list:
    """The values of ``hint``; with none, the ints or strings the module writes in a tuple,
    list or set, and one of the type that it does not, for a function no hint bounds.
    Calling with that one must change nothing where Tanny takes the written ones for the domain."""
    if hint is not MISSING:
        try:
            return domain(hint)
        except LookupError:
            pass
    written = [x for v in module.values() if isinstance(v, (tuple, list, set, frozenset)) for x in v if type(x) in (int, str)]
    if not written or len({type(x) for x in written}) != 1 or hint not in (MISSING, type(written[0])):
        raise LookupError(hint)
    return sorted(set(written)) + [-1 if type(written[0]) is int else "\0outside"]


def encode(v, seen: dict[int, int] | None):
    """A value as a key; with ``seen``, which names share a list, set or dict is part of it."""
    if seen is not None and isinstance(v, (list, set, dict)):
        if id(v) in seen:
            return ("ref", seen[id(v)])
        seen[id(v)] = len(seen)
    if hasattr(v, "__dict__") and not isinstance(v, (type, types.ModuleType, enum.Enum)):
        is_frozen_dc = dataclasses.is_dataclass(v) and getattr(getattr(v, "__dataclass_params__", None), "frozen", False)
        if seen is not None and not is_frozen_dc:
            if id(v) in seen:
                return ("ref", seen[id(v)])
            seen[id(v)] = len(seen)
        return ("obj", type(v).__name__, encode(v.__dict__, seen))
    if isinstance(v, dict):
        return ("dict", tuple(sorted(((encode(k, seen), encode(x, seen)) for k, x in v.items()), key=repr)))
    if isinstance(v, (set, frozenset)):
        return ("set", tuple(sorted((encode(x, seen) for x in v), key=repr)))
    if isinstance(v, (list, tuple)):
        return (type(v).__name__, tuple(encode(x, seen) for x in v))
    return (type(v).__name__, v)


def key(state: dict, sharing: bool = True):
    seen: dict[int, int] | None = {} if sharing else None
    return tuple((n, encode(v, seen)) for n, v in state.items())


class Primed(ast.NodeTransformer):
    """``prime(x)`` as ``x`` of the state after a step."""

    found = False

    def visit_Call(self, node: ast.Call) -> ast.AST:
        match node:
            case ast.Call(func=ast.Name(id="prime"), args=[ast.Name(id=x)], keywords=[]):
                self.found = True
                return ast.Subscript(ast.Name("__after__", ast.Load()), ast.Constant(x), ast.Load())
            case ast.Call(func=ast.Name(id="prime"), args=[ast.Attribute(value=ast.Name(id=o), attr=a)], keywords=[]):
                self.found = True
                return ast.Attribute(ast.Subscript(ast.Name("__after__", ast.Load()), ast.Constant(o), ast.Load()), a, ast.Load())
        return self.generic_visit(node)


@dataclasses.dataclass
class Stated:
    """What the ``if TYPE_CHECKING:`` blocks state, which running the module
    never reaches: each predicate compiled."""

    always: dict = dataclasses.field(default_factory=dict)  # name: (predicate, of steps)
    live: dict = dataclasses.field(default_factory=dict)  # name: (form, predicates)
    fair: list = dataclasses.field(default_factory=list)  # (strong, action, args or None)

    def __bool__(self) -> bool:
        return bool(self.always or self.live or self.fair)

    def names(self) -> set[str]:
        return {*self.always, *self.live}


def compiled(predicate: ast.expr) -> tuple[types.CodeType, bool]:
    primed = Primed()
    tree = ast.fix_missing_locations(ast.Expression(primed.visit(predicate)))
    return compile(tree, "model.py", "eval"), primed.found


def stated(source: str) -> Stated:
    found = Stated()
    for node in ast.parse(source).body:
        if not (isinstance(node, ast.If) and "TYPE_CHECKING" in ast.unparse(node.test)):
            continue
        for line in node.body:
            match line:
                case ast.Import() | ast.ImportFrom() | ast.Pass() | ast.FunctionDef():
                    pass
                case ast.Expr(ast.Call(ast.Name("fair" | "strong_fair" as op), [of], [])):
                    match of:
                        case ast.Name(action):
                            found.fair.append((op == "strong_fair", action, None))
                        case ast.Call(ast.Name(action), args, []):
                            compiled_args = tuple(compile(ast.fix_missing_locations(ast.Expression(a)), "model.py", "eval") for a in args)
                            found.fair.append((op == "strong_fair", action, compiled_args))
                        case _:
                            raise LookupError(f"not judged here: {ast.unparse(line)}")
                case ast.Assign([ast.Name(name)], value):
                    match value:
                        case ast.Call(ast.Name("always"), [ast.Call(ast.Name("eventually"), [p], [])], []):
                            found.live[name] = "infinitely often", [compiled(p)[0]]
                        case ast.Call(ast.Name("eventually"), [ast.Call(ast.Name("always"), [p], [])], []):
                            found.live[name] = "from some point on", [compiled(p)[0]]
                        case ast.Call(ast.Name("eventually"), [p], []):
                            found.live[name] = "some time", [compiled(p)[0]]
                        case ast.Call(ast.Name("leads_to"), [p, q], []):
                            found.live[name] = "leads to", [compiled(p)[0], compiled(q)[0]]
                        case ast.Call(ast.Name("always"), [p], []):
                            found.always[name] = compiled(p)
                        case _:
                            raise LookupError(f"not judged here: {ast.unparse(line)}")
                case _:
                    raise LookupError(f"not judged here: {ast.unparse(line)}")
    return found


def components(nodes: set, edges: dict):
    """The strongly connected components of the graph on ``nodes``."""
    index: dict = {}
    low: dict = {}
    stack: list = []
    on: set = set()
    for root in nodes:
        if root in index:
            continue
        todo = [(root, iter(edges[root]))]
        index[root] = low[root] = len(index)
        stack.append(root)
        on.add(root)
        while todo:
            node, rest = todo[-1]
            for _, after in rest:
                if after not in nodes:
                    continue
                if after not in index:
                    index[after] = low[after] = len(index)
                    stack.append(after)
                    on.add(after)
                    todo.append((after, iter(edges[after])))
                    break
                if after in on:
                    low[node] = min(low[node], index[after])
            else:
                todo.pop()
                if todo:
                    low[todo[-1][0]] = min(low[todo[-1][0]], low[node])
                if low[node] == index[node]:
                    part = set()
                    while node not in part:
                        part.add(stack.pop())
                    on -= part
                    yield part


def fair_cycles(nodes: set, edges: dict, fair: list):
    """The sets of states a fair behavior can stay in for ever, visiting each
    again and again; one state alone is one, by stuttering."""
    for part in components(nodes, edges):
        refused = set()
        for strong, action, args in fair:
            made = lambda label: label[0] == action and (args is None or label[1] == args)
            if any(made(label) and after in part for s in part for label, after in edges[s]):
                continue
            enabled = {s for s in part if any(made(label) for label, _ in edges[s])}
            if strong:
                refused |= enabled
            elif enabled == part:
                break
        else:
            if refused:
                yield from fair_cycles(part - refused, edges, fair)
            else:
                yield part


def reached(start: set, allowed: set, edges: dict) -> set:
    seen = set(start)
    todo = list(start)
    while todo:
        for _, after in edges[todo.pop()]:
            if after in allowed and after not in seen:
                seen.add(after)
                todo.append(after)
    return seen


def holds_over_time(module: dict, properties: Stated, states: dict, edges: dict, initial) -> bool:
    """Whether no fair behavior breaks a property over time."""

    def where(predicate) -> set:
        out = set()
        for k, state in states.items():
            module.update(copy.deepcopy(state))
            try:
                if eval(predicate, module):
                    out.add(k)
            except Exception as e:
                # CPython has no verdict of a predicate that fails over time
                raise LookupError(f"a predicate over time fails: {e!r}") from e
        return out

    fair = [
        (strong, action, None if args is None else tuple(eval(a, module) for a in args))
        for strong, action, args in properties.fair
    ]
    for form, predicates in properties.live.values():
        p = where(predicates[0])
        not_p = states.keys() - p
        if form == "some time":
            region = reached({initial}, not_p, edges) if initial in not_p else set()
            broken_by = any(fair_cycles(region, edges, fair))
        elif form == "infinitely often":
            broken_by = any(fair_cycles(set(not_p), edges, fair))
        elif form == "from some point on":
            broken_by = any(c & not_p for c in fair_cycles(set(states), edges, fair))
        else:
            not_q = states.keys() - where(predicates[1])
            broken_by = any(fair_cycles(reached(p & not_q, not_q, edges), edges, fair))
        if broken_by:
            return False
    return True


def broken(module: dict, properties: Stated, state: dict, after: dict | None = None) -> str | None:
    """The kind of failure ``state`` is, or the step from it to ``after``, if
    it breaks a property."""
    for predicate, of_steps in properties.always.values():
        if of_steps != (after is not None):
            continue
        module.update(copy.deepcopy(state))
        module["__after__"] = copy.deepcopy(after)
        try:
            if not eval(predicate, module):
                return "action-invariant" if of_steps else "invariant"
        except AssertionError:
            return "assertion"
        except Exception:
            return "runtime"
    return None


class Conformance(Exception):
    """A call breaks what its return type says of it: a postcondition, a write set, a result's Where."""


class Many:
    """Every state a call may reach, where a library function it calls returns any value of its set."""

    def __init__(self, results: list):
        self.results = results


class Need(BaseException):
    """A library function is called, and the script of choices has no value for it yet."""

    def __init__(self, values: list):
        self.values = values


PICK = [None]


def libraries(source: str) -> dict[str, list]:
    """What the module's `Library:` says its imports return: `os.path.exists -> False, True`."""
    found = re.search(r"^\s*Library:\s*\n((?:[ \t]+\S.*\n?)+)", source, re.M)
    lines = [l.strip() for l in found.group(1).splitlines()] if found else []
    return {q.strip(): ast.literal_eval(f"[{vs}]") for q, vs in (l.split("->") for l in lines)}


def chosen(library: dict[str, list]):
    """Each library function of the module, replaced by one that asks for its result."""
    undo = []
    for q, values in library.items():
        parts = q.split(".")
        owner = importlib.import_module(parts[0])
        for part in parts[1:-1]:
            try:
                owner = importlib.import_module(f"{owner.__name__}.{part}")
            except (ImportError, AttributeError):
                owner = getattr(owner, part)
        name = parts[-1]
        undo.append((owner, name, vars(owner).get(name)))
        setattr(owner, name, lambda *a, values=values, **k: PICK[0](values))
    return undo


def many(apply, library: dict):
    """`apply`, run once for each way its library calls may return."""
    if not library:
        return apply

    def applied(state, f, args):
        results, scripts = [], [[]]
        while scripts:
            script = scripts.pop()
            taken = iter(script)

            def pick(values):
                try:
                    return next(taken)
                except StopIteration:
                    raise Need(values)

            PICK[0] = pick
            try:
                results.append(apply(state, f, args))
            except Need as need:
                scripts.extend(script + [v] for v in need.values)
        return Many(results)

    return applied


def explore_state(initial: dict, apply, calls: list, check=lambda state, after=None: None, over_time=None) -> tuple[str, str | None, int]:
    """BFS over (snapshot -> after) with `apply(state, f, args)`; `check` says
    what a state or a step breaks."""
    seen = {key(initial)}
    states = {key(initial): initial}
    edges: dict = {key(initial): []}
    # what is counted: sharing changes what a later step does, not the values
    values = {key(initial, False)}
    level, depth = [initial], 0
    if why := check(initial):
        return "FAIL", why, 0
    while level:
        after_level = []
        depth += 1
        for state in level:
            before = key(state)
            for f, args in calls:
                try:
                    afters = apply(state, f, args)
                except AssertionError:
                    return "FAIL", "assertion", depth
                except Conformance:
                    return "FAIL", "conformance", depth
                except Exception:
                    return "FAIL", "runtime", depth
                for after in afters.results if isinstance(afters, Many) else [afters]:
                    k = key(after)
                    if k != before:
                        edges[before].append(((f.__name__, args), k))
                    if k != before and (why := check(state, after)):
                        return "FAIL", why, depth
                    if k != before and k not in seen:
                        if len(seen) == MAX_STATES:
                            return "ERROR", "endless", len(values)
                        if why := check(after):
                            return "FAIL", why, depth
                        seen.add(k)
                        states[k] = copy.deepcopy(after)
                        edges[k] = []
                        values.add(key(after, False))
                        after_level.append(copy.deepcopy(after))
        level = after_level
    if over_time and not over_time(states, edges, key(initial)):
        return "FAIL", "property", 0
    return "PASS", None, len(values)


def method_calls(cls) -> list:
    calls = []
    for name, f in inspect.getmembers(cls, predicate=inspect.isfunction):
        if name.startswith("_"):
            continue
        hints = typing.get_type_hints(f)
        params = list(inspect.signature(f).parameters)[1:]
        try:
            values = [domain(hints[p]) for p in params]
        except LookupError:
            continue
        calls += [(f, args) for args in itertools.product(*values)]
    return calls


@dataclasses.dataclass
class Noted:
    """What a module function's return type, ``Annotated[T, ...]``, says of it:
    each predicate compiled, and the names it may change."""

    requires: list = dataclasses.field(default_factory=list)
    ensures: list = dataclasses.field(default_factory=list)
    modifies: list | None = None


def noted(source: str, module: dict) -> dict[str, Noted]:
    found: dict[str, Noted] = {}
    for node in ast.parse(source).body:
        returns = node.returns if isinstance(node, ast.FunctionDef) else None
        if isinstance(returns, ast.Constant) and isinstance(returns.value, str):
            returns = ast.parse(returns.value, mode="eval").body
        if not (isinstance(returns, ast.Subscript) and isinstance(returns.slice, ast.Tuple)):
            continue
        note = Noted()
        for clause in returns.slice.elts[1:]:
            match clause:
                case ast.Call(ast.Name("Requires" | "Ensures" as kind), [ast.Lambda() as predicate], []):
                    primed = Primed()
                    tree = ast.fix_missing_locations(ast.Expression(primed.visit(predicate)))
                    (note.requires if kind == "Requires" else note.ensures).append(eval(compile(tree, "model.py", "eval"), module))
                case ast.Call(ast.Name("Modifies"), names, []):
                    note.modifies = [n.value for n in names]
        found[node.name] = note
    return found


def wheres(hint) -> list:
    """The predicates of the ``Where`` in an ``Annotated`` hint."""
    return [m.predicate for m in getattr(hint, "__metadata__", ()) if type(m).__name__ == "Where"]


def attribute_wheres(source: str, module: dict, cls) -> dict[str, list]:
    """The ``Where`` of a class's attributes, annotated in its body or as ``self.x: T`` in ``__init__``."""
    # the library keeps a predicate's code, not the module it reads names from
    def inside(predicate):
        return types.FunctionType(predicate.__code__, module, predicate.__name__, predicate.__defaults__, predicate.__closure__)

    hints = {n: [inside(w) for w in wheres(h)] for n, h in typing.get_type_hints(cls, include_extras=True).items()}
    for node in ast.parse(source).body:
        if isinstance(node, ast.ClassDef) and node.name == cls.__name__:
            for init in (n for n in node.body if isinstance(n, ast.FunctionDef) and n.name == "__init__"):
                for n in ast.walk(init):
                    if isinstance(n, ast.AnnAssign) and isinstance(n.target, ast.Attribute):
                        hint = eval(compile(ast.Expression(n.annotation), "model.py", "eval"), module)
                        hints[n.target.attr] = [inside(w) for w in wheres(hint)]
    return hints


def step_failure(note: Noted, module: dict, names: list, args: tuple, before: dict, after: dict, result, returns: list) -> None:
    """Raise Conformance where the call from ``before`` to ``after`` breaks what its return type says."""
    if note.modifies is not None:
        changed = [n for n in before if key({n: before[n]}) != key({n: after[n]})]
        if set(changed) - set(note.modifies):
            raise Conformance("frame")
    module.update(copy.deepcopy(before))
    module["__after__"] = after
    given = dict(zip(names, args), result=result)
    for predicate in note.ensures:
        if not predicate(**{p: given[p] for p in inspect.signature(predicate).parameters}):
            raise Conformance("ensures")
    if not all(w(result) for w in returns):
        raise Conformance("result")


def where_failure(source: str, module: dict, state: dict) -> bool:
    """Whether a state breaks the ``Where`` of a variable's type."""
    view = types.ModuleType("view")
    view.__dict__.update(module)
    hints = typing.get_type_hints(view, include_extras=True)
    return any(not w(state[n]) for n, hint in hints.items() if n in state for w in wheres(hint))


def explore_all(source: str, model_name: str = "model") -> dict[str, tuple[str, str | None, int]]:
    """Verdict, failure kind, and states or trace steps for each model in `source`."""
    mod = types.ModuleType("model")
    module = mod.__dict__
    prev_mod = sys.modules.get("model")
    sys.modules["model"] = mod
    try:
        return _explore_all_in(source, model_name, module)
    finally:
        if prev_mod is None:
            sys.modules.pop("model", None)
        else:
            sys.modules["model"] = prev_mod


def _explore_all_in(source: str, model_name: str, module: dict) -> dict[str, tuple[str, str | None, int]]:
    library = libraries(source)
    undo = chosen(library)
    try:
        return _explore_patched(source, model_name, module, library)
    finally:
        for owner, name, old in undo:
            if old is None:
                delattr(owner, name)
            else:
                setattr(owner, name, old)


def _explore_patched(source: str, model_name: str, module: dict, library: dict) -> dict[str, tuple[str, str | None, int]]:
    exec(compile(source, "model.py", "exec"), module)
    properties = stated(source)
    data = [
        n for n, v in module.items()
        if not n.startswith("__") and not callable(v) and not isinstance(v, types.ModuleType) and typing.get_origin(v) is None
    ]
    classes = [
        v for n, v in module.items()
        if not n.startswith("__")
        and inspect.isclass(v)
        and v.__module__ == "model"
        and not issubclass(v, enum.Enum)
        and not (issubclass(v, tuple) and hasattr(v, "_fields"))
        and not (
            dataclasses.is_dataclass(v)
            and not any(not mn.startswith("_") for mn, _ in inspect.getmembers(v, predicate=inspect.isfunction))
        )
    ]
    notes = noted(source, module)
    fn_calls = []
    for name, f in list(module.items()):
        if not inspect.isfunction(f) or f.__module__ != "model" or name.startswith("_"):
            continue
        hints = typing.get_type_hints(f)
        extras = typing.get_type_hints(f, include_extras=True)
        try:
            values = [probed(hints.get(p, MISSING), module) for p in inspect.signature(f).parameters]
        except LookupError:
            continue
        values = [[v for v in vs if all(w(v) for w in wheres(extras.get(p)))] for p, vs in zip(inspect.signature(f).parameters, values)]
        fn_calls += [(f, args) for args in itertools.product(*values)]

    # as imported: exploring the module's functions changes it
    imported = copy.deepcopy({n: module[n] for n in data})
    instantiated = {
        type(module[n]) for n in data
        if hasattr(module[n], "__dict__") and not isinstance(module[n], (type, types.ModuleType, enum.Enum))
    }
    out: dict[str, tuple[str, str | None, int]] = {}
    if not classes or fn_calls or properties or instantiated:
        initial = copy.deepcopy({n: module[n] for n in data})

        def apply_mod(state, f, args):
            module.update(copy.deepcopy(state))
            note = notes.get(f.__name__)
            names = list(inspect.signature(f).parameters)
            given = dict(zip(names, args))
            module["__after__"] = None
            if note and not all(r(**{p: given[p] for p in inspect.signature(r).parameters}) for r in note.requires):
                return state
            before = copy.deepcopy(state)
            result = f(*args)
            after = {n: module[n] for n in data}
            if note:
                returns = wheres(typing.get_type_hints(f, include_extras=True).get("return"))
                step_failure(note, module, names, args, before, copy.deepcopy(after), result, returns)
            return after

        def check_mod(s, after=None):
            return broken(module, properties, s, after) or ("invariant" if after is None and where_failure(source, module, s) else None)

        out[model_name] = explore_state(initial, many(apply_mod, library), fn_calls, check_mod,
                                        lambda *graph: holds_over_time(module, properties, *graph))

    for cls in classes:
        has_public = any(not n.startswith("_") for n, _ in inspect.getmembers(cls, predicate=inspect.isfunction))
        if cls in instantiated and not has_public:
            continue
        obj = cls()
        # snapshot module data alongside instance attrs so unguarded global writes show up
        initial = copy.deepcopy({"__mod__": imported, "__self__": dict(obj.__dict__)})
        calls = method_calls(cls)

        def apply_cls(state, f, args, cls=cls):
            snap = copy.deepcopy(state)
            module.update(snap["__mod__"])
            inst = cls.__new__(cls)
            inst.__dict__.update(snap["__self__"])
            f(inst, *args)
            return {"__mod__": {n: module[n] for n in data}, "__self__": dict(inst.__dict__)}

        attributes = attribute_wheres(source, module, cls)

        def check_cls(state, after=None, attributes=attributes):
            held = state["__self__"]
            broken = any(not w(held[n]) for n, ws in attributes.items() if n in held for w in ws)
            return "invariant" if after is None and broken else None

        out[cls.__name__] = explore_state(initial, many(apply_cls, library), calls, check_cls)
    return out


def replay(exe: str, path: Path, model: str) -> str:
    """What `tanny check --replay` says of ``model``: its last line."""
    run = subprocess.run([exe, "check", "--replay", "-m", model, "--timeout", "15", str(path)], capture_output=True, text=True, timeout=60)
    return run.stdout.splitlines()[-1] if run.stdout.strip() else run.stderr[-300:]


def where_variables(source: str) -> list[str]:
    """The variables and attributes whose type a module gives a ``Where``."""
    found = [n for n in ast.walk(ast.parse(source)) if isinstance(n, ast.AnnAssign) and "Where" in ast.unparse(n.annotation)]
    return [n.target.id if isinstance(n.target, ast.Name) else n.target.attr for n in found]


def differs(exe: str, path: Path) -> tuple[str | None, str]:
    """What Tanny gets wrong of the module at ``path``, and its verdict."""
    try:
        refs = explore_all(path.read_text(), path.stem)
    except Exception as e:
        refs = {path.stem: ("ERROR", repr(e), 0)}
    endless = any(why == "endless" for _, why, _ in refs.values())
    command = [exe, "check", "--json", "--memory", "1G", "--timeout", "2" if endless else "15", str(path)]
    try:
        run = subprocess.run(command, capture_output=True, text=True, timeout=30)
    except subprocess.TimeoutExpired:
        return (None, "endless") if endless else ("timeout after 30s", "timeout")
    if run.returncode not in (0, 1, 2) or not run.stdout.strip():
        return f"exit {run.returncode}: {run.stderr[-1500:]}", "CRASH"
    report = json.loads(run.stdout)
    if not report["verdicts"]:
        return f"no verdict: {report}", "NONE"
    summary = ""
    for got in report["verdicts"]:
        verdict, kind = got["verdict"], got["kind"]
        tanny = verdict + (f" {kind}" if kind else "")
        if kind in (*BROKEN, "property"):
            # which broke: a property the module states
            tanny += f" {got['name']}"
            if got["name"] not in stated(path.read_text()).names() | set(where_variables(path.read_text())):
                return f"{tanny} is not stated: {got['detail'][:600]}", tanny
        if verdict == "ERROR":
            if endless and kind == "timeout":
                if not summary or got["model"] == path.stem:
                    summary = "endless"
                continue
            why = re.sub(r"^.*?\.py:\d+:(\d+:)? *", "", got["detail"].splitlines()[0])
            why = re.sub(r"\b(xs|ys|zs|t|s|n|flag|who|act\d)\b", "_", why)
            if (got["model"] == path.stem and not summary.startswith("FAIL")) or not summary or not summary.startswith(("FAIL", "ERROR")):
                summary = f"{tanny}: {why[:110]}"
            if kind in REFUSALS:
                continue
            return f"{tanny}: {got['detail'][:600]}", tanny
        if got["model"] not in refs:
            return f"unexpected model {got['model']} (CPython had {list(refs)})", tanny
        ref, why, n = refs[got["model"]]
        if why == "endless":
            if verdict == "PASS" and int(got["detail"].split(" states")[0]) < n:
                return f"Python had {n} states and more, Tanny {got['detail']}", "endless"
            if not summary:
                summary = "endless"
            continue
        python = f"Python {ref}{f' {why}' if why else ''} at {n}"
        if ref != verdict:
            return f"{got['model']}: {python}, Tanny {tanny}: {got['detail'][:600]}", tanny
        if ref == "PASS" and int(got["detail"].split(" states")[0]) != n:
            return f"{got['model']}: {python} states, Tanny {got['detail']}", tanny
        # a trace lists the states reached: a call that fails reaches none, one
        # that breaks a property does
        # a behavior over time is a lasso, of no one length
        if ref == "FAIL" and kind != "property" and len(got["trace"]) != n + (kind in BROKEN):
            return f"{got['model']}: {python} steps, Tanny {len(got['trace'])}: {got['trace']}", tanny
        # the trace ends in the call that fails, which CPython runs to the same failure: an
        # assertion, or a runtime error of an action; or it loops, which CPython runs once
        # a failure found with a value a library call may give is not the real program's: replay runs that one
        if ref == "FAIL" and not libraries(path.read_text()) and (kind == "assertion" or got.get("failing") or any(t.startswith("back to state") for t in got["trace"])) and not (replayed := replay(exe, path, got["model"])).startswith("reproduced"):
            return f"{got['model']}: {python}, Tanny's call {got.get('failing')} in {got['trace']}: {replayed}", tanny
        if got["model"] == path.stem or not summary or (verdict == "FAIL" and not summary.startswith("FAIL")):
            summary = tanny
    return None, summary


VALUES = {"n": "0", "flag": "False", "xs": "[]", "ys": "[0]", "s": "set()", "who": "None"}
HINTS = {"xs": "list[int]", "s": "set[int]", "who": "int | None"}
STEPS = {
    "n": ["n += 1", "n -= 1", "n = k", "n = twice(k)", "n = len(xs)", "n = len(s)"],
    "flag": ["flag = not flag", "flag = k == 1"],
    "xs": ["xs.append(k)", "xs.pop()", "xs = []", "xs = list(ys)", "xs[0] = k"],
    "ys": ["ys.append(k)", "ys = [k]", "ys = xs + [k]"],
    "s": ["s.add(k)", "s.discard(k)", "s = set()", "s = {*s, k}"],
    "who": ["who = k", "who = None"],
}
# what shares a value, chosen rarely: Tanny mostly refuses it
SHARING = ["xs = ys", "ys = xs", "_add(xs, k)", "n = _size()", "zs = xs\n    zs.append(k)", "t = s\n    t.add(k)"]
GUARDS = ["n >= 2", "n < 0", "flag", "not flag", "len(xs) >= 2", "len(ys) >= 2", "k in s", "who is None", "who == k", "not xs", "len(s) >= 2"]
CHECKS = ["n <= 1", "n >= 0", "len(xs) <= 1", "len(ys) <= 2", "len(s) <= 1", "xs != ys", "who != 1", "n != 2 or flag"]
# what `always` states, some of it reading what may fail
PROPERTIES = CHECKS + [
    "n <= 3",
    "len(xs) <= 3",
    "len(ys) <= 3",
    "len(s) <= 2",
    "who is None or who in {0, 1}",
    "not flag or flag",
    "all(x >= 0 for x in xs)",
    "any(x == 0 for x in ys) or len(ys) < 3",
    "not xs or xs[0] >= 0",
    "xs[0] >= 0",
    "n >= -2 and len(s) <= 2",
]
# and of every step
STEP_PROPERTIES = [
    "prime(n) >= n",
    "prime(n) <= n + 1",
    "prime(n) != n or n == 0",
    "prime(flag) or not flag",
    "len(prime(xs)) <= len(xs) + 1",
    "len(prime(ys)) >= len(ys)",
    "len(prime(s)) >= len(s)",
    "prime(who) is None or who is None or prime(who) == who",
    "prime(xs) != xs or prime(n) != n",
]
# what a property over time asks of a state: none of it can fail
MOMENTS = ["n >= 2", "n == 0", "n < 0", "flag", "not flag", "len(xs) >= 1", "not xs", "len(s) == 2", "len(ys) == 1", "who is None", "who == 0"]
OVER_TIME = ["eventually({})", "always(eventually({}))", "eventually(always({}))", "leads_to({}, {})"]
HAZARDS = ["zs = xs", "xs.append(0)", "s.add(1)", "for i in (1,):\n    n = i", "if True:\n    flag = True", "del flag", "n = 1", "zs = ys"]


def body_uses(lines: list[str]) -> list[str]:
    text = "\n".join(lines)
    return [n for n in VALUES if re.search(rf"\b{n}\b", text)]


def module_of(rng: random.Random) -> str:
    names = rng.sample(list(VALUES), rng.randint(2, 4))
    ok = lambda text: all(n in names for n in body_uses([text])) and ("_size" not in text or "xs" in names)
    head = ["from typing import TYPE_CHECKING, Literal", ""]
    head += [f"{n}: {HINTS[n]} = {VALUES[n]}" if n in HINTS else f"{n} = {VALUES[n]}" for n in names]
    if rng.random() < 0.05 and (hazards := [h for h in HAZARDS if ok(h)]):
        head.append(rng.choice(hazards))
    out = head + ["", ""]
    if "xs" in names:
        out += ["def _add(into, k):", "    into.append(k)", "", ""]
    if "n" in names:
        out += ["def twice(k: Literal[0, 1]) -> int:", "    return k + k", "", ""]
    if rng.random() < 0.04:
        out += ["def quot(k: Literal[0, 1]) -> int:", "    return 2 // k", "", ""]
    for i in range(rng.randint(1, 3)):
        guards = [g for g in GUARDS if ok(g)]
        steps = [s for n in names for s in STEPS[n] if ok(s)]
        shared = [s for s in SHARING if ok(s)]
        checks = [c for c in CHECKS if ok(c)]
        lines = []
        if guards and rng.random() < 0.9:
            lines += [f"if {rng.choice(guards)}:", "    " + rng.choice(["return", "return", "return", "raise ValueError"])]
        lines += [rng.choice(shared if shared and rng.random() < 0.06 else steps) for _ in range(rng.randint(1, 3))]
        if checks and rng.random() < 0.35:
            lines.append(f"assert {rng.choice(checks)}")
        text = "\n    ".join(lines)
        written = [n for n in names if re.search(rf"(^|\n)\s*{n}\s*([-+]?=)[^=]", text)]
        # a name left out of `global` is the function's own
        if written and rng.random() < 0.08:
            written.remove(rng.choice(written))
        if written:
            text = f"global {', '.join(written)}\n    {text}"
        out += [f"def act{i}(k: Literal[0, 1]):", f"    {text}", "", ""]
    if "_size()" in "\n".join(out):
        out[2 + len(head):2 + len(head)] = ["def _size(into=xs):", "    return len(into)", "", ""]
    if rng.random() < 0.8:
        # prime is of state: what some function writes
        written = "\n".join(out)
        state = {n for n in names if re.search(rf"global [^\n]*\b{n}\b|\b{n}(\.(append|add|pop|discard)\(|\[0\] =)", written)}
        steps = [c for c in STEP_PROPERTIES if ok(c) and set(re.findall(r"prime\((\w+)\)", c)) <= state]
        pools = [[c for c in PROPERTIES if ok(c)], steps]
        checks = [rng.choice(rng.choice([p for p in pools if p])) for _ in range(rng.randint(1, 2))]
        out += ["if TYPE_CHECKING:", "    from tanny import always, prime", ""]
        out += [f"    p{i} = always({c})" for i, c in enumerate(checks)]
        moments = [m for m in MOMENTS if ok(m)]
        if rng.random() < 0.5:
            out.insert(-len(checks), "    from tanny import eventually, fair, leads_to, strong_fair")
            form = rng.choice(OVER_TIME)
            out.append(f"    q = {form.format(rng.choice(moments), rng.choice(moments))}")
            for i in range(written.count("def act")):
                if rng.random() < 0.7:
                    op = rng.choice(["fair", "fair", "strong_fair"])
                    of = rng.choice([f"act{i}", f"act{i}", f"act{i}(0)", f"act{i}(1)"])
                    out.append(f"    {op}({of})")
        out.append("")
    return "\n".join(out)


def class_of(rng: random.Random) -> str:
    """A random plain class exercising __init__ state, class constants, helpers, and hazards."""
    names = rng.sample(list(VALUES), rng.randint(2, 4))
    ok = lambda text: all(n in names for n in body_uses([text]))
    cls_steps = {
        "n": ["self.n += 1", "self.n -= 1", "self.n = k", "self.n = self._twice(k)", "self.n = len(self.xs)", "self.n = len(self.s)"],
        "flag": ["self.flag = not self.flag", "self.flag = k == 1"],
        "xs": ["self.xs.append(k)", "self.xs.pop()", "self.xs.remove(k)", "self.xs = []", "self.xs = list(self.ys)", "self.xs[0] = k"],
        "ys": ["self.ys.append(k)", "self.ys = [k]", "self.ys = self.xs + [k]"],
        "s": ["self.s.add(k)", "self.s.discard(k)", "self.s = set()", "self.s = {*self.s, k}"],
        "who": ["self.who = k", "self.who = None"],
    }
    if "n" in names and "xs" in names:
        cls_steps["xs"].append("self.n = self.xs.pop()")
    cls_sharing = [
        "self.xs = self.ys",
        "self.ys = self.xs",
        "zs = self.xs\n        zs.append(k)",
        "t = self.s\n        t.add(k)",
        "other = self\n        other.n = k",
        "self.extra = k",
    ]
    cls_guards = [
        "self.n >= self.LIMIT", "self.n < 0", "self.flag", "not self.flag",
        "len(self.xs) >= self.LIMIT", "len(self.ys) >= self.LIMIT", "k in self.s",
        "self.who is None", "self.who == k", "not self.xs", "len(self.s) >= self.LIMIT",
    ]
    cls_checks = [
        "self.n <= self.LIMIT", "self.n >= 0", "len(self.xs) <= self.LIMIT",
        "len(self.ys) <= self.LIMIT", "len(self.s) <= self.LIMIT",
        "self.xs != self.ys", "self.who != 1", "self.n != 2 or self.flag",
    ]
    lines = ["from typing import Literal", "", "class Box:"]
    lines.append("    LIMIT = 2")
    use_cls_hints = rng.random() < 0.5
    if use_cls_hints:
        for n in names:
            if n in HINTS:
                lines.append(f"    {n}: {HINTS[n]}")
    if rng.random() < 0.02 and "xs" in names:
        lines.append("    bad: list[int] = []")
    lines.append("")
    lines.append("    def __init__(self):")
    for n in names:
        if n in HINTS and not use_cls_hints:
            lines.append(f"        self.{n}: {HINTS[n]} = {VALUES[n]}")
        else:
            lines.append(f"        self.{n} = {VALUES[n]}")
    lines.append("")
    if "n" in names:
        lines += ["    def _twice(self, k: int) -> int:", "        return k + k", ""]
    for i in range(rng.randint(1, 3)):
        guards = [g for g in cls_guards if ok(g)]
        steps = [s for n in names for s in cls_steps[n] if ok(s)]
        shared = [s for s in cls_sharing if ok(s)]
        checks = [c for c in cls_checks if ok(c)]
        body = []
        if guards and rng.random() < 0.9:
            body += [f"if {rng.choice(guards)}:", "    " + rng.choice(["return", "return", "return", "raise ValueError"])]
        body += [rng.choice(shared if shared and rng.random() < 0.03 else steps) for _ in range(rng.randint(1, 3))]
        if checks and rng.random() < 0.35:
            body.append(f"assert {rng.choice(checks)}")
        if rng.random() < 0.015 and i > 0:
            body.append("self.act0(k)")
        text = "\n        ".join(body)
        lines += [f"    def act{i}(self, k: Literal[0, 1]):", f"        {text}", ""]
    return "\n".join(lines)


def object_module_of(rng: random.Random) -> str:
    """A random plain module with a module-level object (`bank = Box()`),
    method calls, direct field access, properties, and occasional hazards."""
    lines = ["from typing import TYPE_CHECKING, Literal", "", "class Box:"]
    lines.append("    LIMIT = 2")
    with_xs = rng.random() < 0.5
    with_flag = rng.random() < 0.5
    lines += ["", "    def __init__(self):", "        self.n = 0"]
    if with_xs:
        lines.append("        self.xs: list[int] = []")
    if with_flag:
        lines.append("        self.flag = False")
    lines += ["", "    def _val(self) -> int:", "        return self.n"]
    has_add = rng.random() < 0.8
    if has_add:
        lines += ["", "    def add(self, k: Literal[0, 1]):"]
        if rng.random() < 0.7:
            lines += ["        if self.n >= self.LIMIT:", "            return"]
        lines.append("        self.n += k")
    if with_xs:
        lines += ["", "    def push(self, k: Literal[0, 1]):"]
        lines += ["        if len(self.xs) >= self.LIMIT:", "            return"]
        lines.append("        self.xs.append(k)")
    lines += ["", "", "bank = Box()", ""]
    with_count = rng.random() < 0.5
    if with_count:
        lines += ["count = 0", ""]
    for i in range(rng.randint(1, 3)):
        body = []
        if with_count and rng.random() < 0.4:
            body.append("global count")
        if rng.random() < 0.02:
            body.append("other = bank")
        elif rng.random() < 0.02 and with_xs:
            body += ["ys = bank.xs", "ys.append(k)"]
        elif rng.random() < 0.02:
            body.append("bank.extra = k")
        elif has_add and rng.random() < 0.65:
            body.append("bank.add(k)")
            if with_count and rng.random() < 0.5:
                body += ["if count < 2:", "    count += 1"]
        elif with_xs and rng.random() < 0.6:
            choice = rng.choice(["bank.push(k)", "bank.xs.pop()", "bank.xs.remove(k)"])
            body.append(choice)
        elif with_flag and rng.random() < 0.5:
            body.append("bank.flag = not bank.flag")
        else:
            body += ["if bank.n < bank.LIMIT:", "    bank.n += k"]
        if rng.random() < 0.35:
            body.append(rng.choice(["assert bank.n <= bank.LIMIT", "assert bank._val() >= 0"]))
        text = "\n    ".join(body)
        lines += [f"def act{i}(k: Literal[0, 1]):", f"    {text}", ""]
    if rng.random() < 0.8:
        props = [
            "bank.n <= bank.LIMIT",
            "bank.n <= 1",
            "bank._val() >= 0",
            "prime(bank.n) >= bank.n",
            "prime(bank.n) <= bank.n + 1",
        ]
        if with_xs:
            props += ["len(bank.xs) <= bank.LIMIT", "len(prime(bank.xs)) <= len(bank.xs) + 1"]
        if with_flag:
            props += ["bank.flag or not bank.flag"]
        if has_add and rng.random() < 0.03:
            props = ["bank.add(0) is None"]
        lines += ["if TYPE_CHECKING:", "    from tanny import always, prime", ""]
        for i, p in enumerate(rng.sample(props, min(len(props), rng.randint(1, 2)))):
            lines.append(f"    p{i} = always({p})")
        lines.append("")
    return "\n".join(lines)


def enum_module_of(rng: random.Random) -> str:
    """A random plain module using Enum members in state, collections,
    parameters, objects, properties, comparisons, and occasional hazards."""
    style = rng.choice(["from", "from_auto", "import"])
    lines = ["from typing import TYPE_CHECKING, Literal"]
    if style == "from":
        lines.append("from enum import Enum")
    elif style == "from_auto":
        lines.append("from enum import Enum, auto")
    else:
        lines.append("import enum")
    lines.append("")

    base = "enum.Enum" if style == "import" else "Enum"
    auto_expr = "enum.auto()" if style == "import" else "auto()"
    color_vals = ["auto", "auto", "auto"] if style == "from_auto" else ["1", "2", "3"]
    if rng.random() < 0.02:
        color_vals = ["1", "1", "2"] if style != "from_auto" else ["1", "auto", "2"]
    lines.append(f"class Color({base}):")
    for name, val in zip(("RED", "GREEN", "BLUE"), color_vals):
        lines.append(f"    {name} = {auto_expr if val == 'auto' else val}")
    lines.append("")

    two_enums = rng.random() < 0.4
    if two_enums:
        lines.append(f"class Mode({base}):")
        lines.append(f"    ON = {auto_expr if style == 'from_auto' else repr('on')}")
        lines.append(f"    OFF = {auto_expr if style == 'from_auto' else repr('off')}")
        lines.append("")

    with_opt = rng.random() < 0.4
    with_set = rng.random() < 0.4
    with_dict = rng.random() < 0.35
    with_obj = rng.random() < 0.4
    lines.append("DEFAULT = Color.RED")
    lines.append("c = Color.RED")
    if with_opt:
        lines.append("opt: Color | None = None")
    if with_set:
        lines.append("seen: set[Color] = set()")
    if with_dict:
        lines.append("counts: dict[Color, int] = {}")
    lines.append("")

    obj_hazard_kind = None
    if with_obj:
        h = rng.random()
        if h < 0.02:
            obj_hazard_kind = "caller_binds"
        elif h < 0.04:
            obj_hazard_kind = "kw_only"
        elif h < 0.06:
            obj_hazard_kind = "loop_local"
        lines += [
            "class Lamp:",
            "    def __init__(self):",
            "        self.color = Color.RED",
            "",
            "    def set_color(self, target: Color):",
            "        self.color = target",
            "",
        ]
        if obj_hazard_kind == "caller_binds":
            lines += ["    def set_default(self):", "        self.color = Color.GREEN", ""]
        elif obj_hazard_kind == "kw_only":
            lines += ["    def set_kw(self, *, target: Color):", "        self.color = target", ""]
        elif obj_hazard_kind == "loop_local":
            lines += [
                "    def step(self, first: bool):",
                "        if first:",
                "            picked = Color.GREEN",
                "        self.color = picked",
                "",
            ]
        lines += ["lamp = Lamp()", ""]

    n_acts = rng.randint(1, 3)
    for i in range(n_acts):
        param_ty = rng.choice(["Color", "Literal[Color.RED, Color.GREEN]"])
        globals_needed = ["c"]
        if with_opt:
            globals_needed.append("opt")
        if with_set:
            globals_needed.append("seen")
        if with_dict:
            globals_needed.append("counts")
        if i == 0 and obj_hazard_kind == "caller_binds":
            lines += [f"def act{i}(Color: bool):", "    lamp.set_default()", ""]
            continue
        if i == 0 and obj_hazard_kind == "kw_only":
            lines += [f"def act{i}(x: {param_ty}):", "    lamp.set_kw(x)", ""]
            continue
        if i == 0 and obj_hazard_kind == "loop_local":
            lines += [f"def act{i}(x: {param_ty}):", "    for j in range(2):", "        lamp.step(j == 0)", ""]
            continue
        body = [f"global {', '.join(globals_needed)}"]
        hazard = rng.random()
        if hazard < 0.02:
            body.append("c = Color.NOPE")
        elif hazard < 0.04:
            body.append("assert c < Color.GREEN")
        elif hazard < 0.06:
            body.append("assert Color is not None")
        elif hazard < 0.08:
            body.append("Color.RED = x")
        else:
            choice = rng.choice(["set", "cycle", "is", "opt", "seen", "dict", "obj", "cross"])
            if choice == "opt" and with_opt:
                body.append("opt = None if opt is x else x")
            elif choice == "seen" and with_set:
                body.append("seen.add(x)")
            elif choice == "dict" and with_dict:
                body.append("counts[x] = counts.get(x, 0) + 1 if counts.get(x, 0) < 2 else 2")
            elif choice == "obj" and with_obj:
                body.append("lamp.set_color(x)")
            elif choice == "cycle":
                body.append("c = Color.GREEN if c == Color.RED else (Color.BLUE if c == Color.GREEN else Color.RED)")
            elif choice == "is":
                body.append("if c is Color.RED:")
                body.append("    c = x")
                body.append("elif c is not Color.BLUE:")
                body.append("    c = Color.BLUE")
            elif choice == "cross" and two_enums:
                body.append("if c != Mode.ON and c != 1:")
                body.append("    c = x")
            else:
                body.append("c = x")
        if rng.random() < 0.35:
            checks = ["assert c in (Color.RED, Color.GREEN, Color.BLUE)", "assert c", "assert c == c"]
            if with_opt:
                checks.append("assert opt is None or opt in (Color.RED, Color.GREEN, Color.BLUE)")
            if two_enums:
                checks.append("assert c != Mode.ON")
            body.append(rng.choice(checks))
        text = "\n    ".join(body)
        lines += [f"def act{i}(x: {param_ty}):", f"    {text}", ""]

    if rng.random() < 0.8:
        props = [
            "c in (Color.RED, Color.GREEN, Color.BLUE)",
            "c != Color.BLUE",
            "c is not Color.GREEN",
            "prime(c) == c",
            "prime(c) == c or prime(c) != c",
            "c == DEFAULT or c != DEFAULT",
        ]
        if with_opt:
            props.append("opt is None or opt in (Color.RED, Color.GREEN, Color.BLUE)")
        if with_obj:
            props.append("lamp.color in (Color.RED, Color.GREEN, Color.BLUE)")
        if with_set:
            props.append("len(seen) <= 3")
        if two_enums:
            props.append("c != Mode.OFF")
        lines += ["if TYPE_CHECKING:", "    from tanny import always, prime", ""]
        for i, p in enumerate(rng.sample(props, min(len(props), rng.randint(1, 2)))):
            lines.append(f"    p{i} = always({p})")
        if rng.random() < 0.4:
            lines.insert(-2 if lines[-2].startswith("    p0") else -1, "    from tanny import eventually, fair, leads_to, strong_fair")
            live_form = rng.choice(["eventually(c == Color.GREEN)", "leads_to(c == Color.RED, c == Color.GREEN)"])
            lines.append(f"    q = {live_form}")
            if rng.random() < 0.5:
                op = rng.choice(["fair", "strong_fair"])
                lines.append(f"    {op}(act0)")
        lines.append("")
    return "\n".join(lines)


def match_module_of(rng: random.Random) -> str:
    """A random plain module exercising match/case statements."""
    with_enum = rng.random() < 0.65
    with_seq = rng.random() < 0.5
    with_map = rng.random() < 0.4
    with_opt = rng.random() < 0.4
    with_obj = rng.random() < 0.25
    probe = rng.random() < 0.08
    lines = ["from typing import TYPE_CHECKING, Literal"]
    if with_enum:
        lines += [
            "from enum import Enum",
            "",
            "class State(Enum):",
            "    A = 1",
            "    B = 2",
            "    C = 3",
            "",
        ]
    else:
        lines.append("")
    if with_obj:
        lines += [
            "class Box:",
            "    MAX = 2",
            "    def __init__(self) -> None:",
            "        self.v = 0",
            "    def bump(self) -> None:",
            "        match self.v:",
            "            case 0:",
            "                self.v = 1",
            "            case 1:",
            "                self.v = 2",
            "            case _:",
            "                self.v = 0",
            "",
            "box = Box()",
            "",
        ]
    lines.append(f"n = {rng.choice([0, 1, 2])}")
    if with_enum:
        lines.append(f"st = State.{rng.choice(['A', 'B', 'C'])}")
    if with_opt:
        lines.append("opt: bool | None = None")
    if with_seq:
        lines.append("xs: list[int] = [0, 1]")
    if with_map:
        lines.append('mp: dict[str, int] = {"a": 1, "b": 2}')
    lines.append("")

    n_acts = rng.randint(1, 3)
    for i in range(n_acts):
        p_ty = rng.choice(["bool", "Literal[0, 1, 2]", 'Literal["a", "b"]'] + (["State"] if with_enum else []))
        globals_list = ["n"] + (["st"] if with_enum else []) + (["opt"] if with_opt else [])
        body = [f"global {', '.join(globals_list)}"]
        if probe and i == 0:
            kind = rng.choice(["class_pat", "global_pat", "strict_subj", "alias_mut"])
            if kind == "class_pat":
                body += ["match n:", "    case int(v):", "        n = v"]
            elif kind == "global_pat":
                body += ["match 0:", "    case n:", "        pass"]
            elif kind == "strict_subj":
                body += ["match 1 // 0:", "    case _:", "        pass"]
            else:
                if with_seq:
                    body += ["match xs:", "    case y:", "        y.append(1)"]
                else:
                    body += ["match n:", "    case 0:", "        n = 1", "    case _:", "        n = 0"]
        else:
            shape = rng.choice(
                ["int_val", "guard_bind", "or_pat"]
                + (["enum_val", "tuple_enum"] if with_enum else [])
                + (["bool_sing"] if p_ty == "bool" else [])
                + (["none_sing"] if with_opt else [])
                + (["seq_pat"] if with_seq else [])
                + (["map_pat"] if with_map else [])
                + (["obj_pat"] if with_obj else [])
            )
            if shape == "int_val":
                body += [
                    "match n:",
                    "    case 0:",
                    f"        n = {rng.choice([1, 2])}",
                    "    case 1 | 2:",
                    f"        n = {rng.choice([0, 1, 2])}",
                    "    case _:",
                    "        n = 0",
                ]
            elif shape == "guard_bind":
                body += [
                    "match n:",
                    "    case y if y >= 2:",
                    "        n = 0",
                    "    case _:",
                    "        n = y + 1",
                ]
            elif shape == "or_pat":
                if with_enum:
                    body += [
                        "match (st, n):",
                        "    case (State.A, v) | (State.B, v):",
                        "        n = v if v < 2 else 2",
                        "        st = State.C",
                        "    case _:",
                        "        st = State.A",
                        "        n = 0",
                    ]
                else:
                    body += [
                        "match (n, 1):",
                        "    case (0, v) | (1, v):",
                        "        n = v",
                        "    case _:",
                        "        n = 0",
                    ]
            elif shape == "enum_val":
                body += [
                    "match st:",
                    "    case State.A:",
                    "        st = State.B",
                    "    case State.B:",
                    "        st = State.C",
                    "    case State.C:",
                    "        st = State.A",
                ]
            elif shape == "tuple_enum":
                body += [
                    "match (st, n):",
                    "    case (State.A, 0):",
                    "        st = State.B",
                    "        n = 1",
                    "    case (State.B, 1):",
                    "        st = State.C",
                    "        n = 2",
                    "    case _:",
                    "        st = State.A",
                    "        n = 0",
                ]
            elif shape == "bool_sing":
                body += [
                    "match x:",
                    "    case True:",
                    f"        n = {rng.choice([1, 2])}",
                    "    case False:",
                    "        n = 0",
                ]
            elif shape == "none_sing":
                body += [
                    "match opt:",
                    "    case None:",
                    "        opt = True",
                    "    case True:",
                    "        opt = False",
                    "    case False:",
                    "        opt = None",
                ]
            elif shape == "seq_pat":
                if rng.random() < 0.5:
                    body += [
                        "match xs:",
                        "    case [0, *rest]:",
                        "        n = len(rest)",
                        "    case [a, b]:",
                        "        n = a if a <= 2 else 2",
                        "    case _:",
                        "        n = 0",
                    ]
                else:
                    body += [
                        "t = (n, 1, 2)",
                        "match t:",
                        "    case (0, *rest):",
                        "        assert rest == [1, 2]",
                        "        n = 1",
                        "    case (head, *mid, last):",
                        "        assert mid == [1] and last == 2",
                        "        n = head if head < 2 else 0",
                    ]
            elif shape == "map_pat":
                body += [
                    "match mp:",
                    '    case {"a": v, **rest}:',
                    '        assert "a" not in rest',
                    "        n = v if v <= 2 else 2",
                    "    case _:",
                    "        n = 0",
                ]
            elif shape == "obj_pat":
                body += [
                    "match box.v:",
                    "    case box.MAX:",
                    "        box.v = 0",
                    "    case _:",
                    "        box.bump()",
                ]
        if rng.random() < 0.35:
            body.append(rng.choice(["assert n <= 2", "assert n <= 1", "assert n >= 0"]))
        text = "\n    ".join(body)
        lines += [f"def act{i}(x: {p_ty}):", f"    {text}", ""]

    if rng.random() < 0.8:
        props = [
            "n <= 2",
            "n <= 1",
            "n >= 0",
            "prime(n) >= 0",
            "prime(n) - n <= 1",
        ]
        if with_enum:
            props += ["st in (State.A, State.B, State.C)", "st != State.C"]
        if with_opt:
            props.append("opt is None or opt in (True, False)")
        if with_obj:
            props.append("box.v <= 2")
        lines += ["if TYPE_CHECKING:", "    from tanny import always, prime", ""]
        for i, p in enumerate(rng.sample(props, min(len(props), rng.randint(1, 2)))):
            lines.append(f"    p{i} = always({p})")
        if rng.random() < 0.45:
            lines.insert(-2 if lines[-2].startswith("    p0") else -1, "    from tanny import eventually, fair, leads_to, strong_fair")
            if with_enum:
                live_form = rng.choice(["eventually(st == State.C)", "leads_to(st == State.A, st == State.C)"])
            else:
                live_form = rng.choice(["eventually(n == 2)", "leads_to(n == 0, n == 2)"])
            lines.append(f"    q = {live_form}")
            if rng.random() < 0.5:
                op = rng.choice(["fair", "strong_fair"])
                lines.append(f"    {op}(act0)")
    return "\n".join(lines)


def dataclass_module_of(rng: random.Random) -> str:
    """A random plain module using @dataclass records (mutable and frozen),
    defaults, field(default_factory=...), equality, properties, and hazards."""
    frozen = rng.random() < 0.45
    style = rng.choice(["from", "from_field", "import"])
    lines = ["from typing import TYPE_CHECKING, Literal"]
    if style == "from":
        lines.append("from dataclasses import dataclass")
    elif style == "from_field":
        lines.append("from dataclasses import dataclass, field")
    else:
        lines.append("import dataclasses")
    lines.append("")

    dc = "dataclasses.dataclass" if style == "import" else "dataclass"
    fld = "dataclasses.field" if style == "import" else "field"
    hazard = rng.random()
    eq_false = hazard < 0.02
    mut_default = 0.02 <= hazard < 0.04
    with_xs = (style != "from") and rng.random() < 0.4
    if eq_false:
        dec = f"@{dc}(eq=False)"
    elif frozen:
        dec = f"@{dc}(frozen=True)"
    else:
        dec = f"@{dc}"
    lines += [dec, "class Point:", "    x: int = 0", "    y: int = 0"]
    if mut_default:
        lines.append("    xs: list[int] = []")
    elif with_xs and not frozen:
        lines.append(f"    xs: list[int] = {fld}(default_factory=list)")
    elif style == "from_field" and rng.random() < 0.5:
        lines.append(f"    tag: str = {fld}(default='a')")
    lines.append("")

    two_types = rng.random() < 0.35
    if two_types:
        lines += [f"@{dc}(frozen=True)", "class Other:", "    x: int = 0", "    y: int = 0", ""]

    use_set = frozen and rng.random() < 0.5
    use_opt = rng.random() < 0.35
    lines.append("p = Point(0, 0)")
    if use_set:
        lines.append("seen: set[Point] = set()")
    if use_opt:
        lines.append("opt: Point | None = None")
    lines.append("")

    for i in range(rng.randint(1, 3)):
        globals_needed = ["p"]
        if use_opt:
            globals_needed.append("opt")
        body = [f"global {', '.join(globals_needed)}"]
        h = rng.random()
        if h < 0.02 and frozen:
            body.append("p.x = k")
        elif h < 0.04:
            body.append("assert p.missing == 0")
        elif h < 0.06 and not frozen:
            body += ["q = p", "q.x = k"]
        elif frozen:
            choice = rng.choice(["replace", "kw", "seen", "opt", "eq"])
            if choice == "seen" and use_set:
                body.append("seen.add(Point(k, p.y))")
            elif choice == "opt" and use_opt:
                body.append("opt = None if opt == p else Point(k, 0)")
            elif choice == "kw":
                body.append("p = Point(x=k, y=p.y)")
            else:
                body.append("if p.x < 2:")
                body.append("    p = Point(p.x + k, p.y)")
        else:
            choice = rng.choice(["mutate", "aug", "replace", "xs", "opt"])
            if choice == "xs" and with_xs and not mut_default:
                body.append("if len(p.xs) < 2:")
                body.append("    p.xs.append(k)")
            elif choice == "mutate":
                body.append("if p.x < 2:")
                body.append("    p.x = p.x + k")
            elif choice == "aug":
                body.append("if p.x < 2:")
                body.append("    p.x += k")
            elif choice == "opt" and use_opt:
                body.append("opt = None if opt is not None else Point(k, 0)")
            else:
                body.append("p = Point(k, p.y)")
        if rng.random() < 0.35:
            checks = ["assert p.x <= 2", "assert p == Point(p.x, p.y)", "assert p != (p.x, p.y)"]
            if two_types:
                checks.append("assert p != Other(p.x, p.y)")
            body.append(rng.choice(checks))
        text = "\n    ".join(body)
        lines += [f"def act{i}(k: Literal[0, 1]):", f"    {text}", ""]

    if rng.random() < 0.8:
        props = ["p.x <= 2", "p.x <= 1", "prime(p.x) >= p.x", "prime(p).x <= p.x + 1", "p == Point(p.x, p.y)"]
        if use_set:
            props.append("len(seen) <= 3")
        if use_opt:
            props.append("opt is None or opt.x <= 2")
        if two_types:
            props.append("p != Other(0, 0)")
        lines += ["if TYPE_CHECKING:", "    from tanny import always, prime", ""]
        for i, pr_expr in enumerate(rng.sample(props, min(len(props), rng.randint(1, 2)))):
            lines.append(f"    p{i} = always({pr_expr})")
        if rng.random() < 0.35:
            lines.insert(-2 if lines[-2].startswith("    p0") else -1, "    from tanny import eventually, fair, leads_to")
            lines.append(f"    q = {rng.choice(['eventually(p.x == 1)', 'leads_to(p.x == 0, p.x == 1)'])}")
            if rng.random() < 0.5:
                lines.append("    fair(act0)")
        lines.append("")
    return "\n".join(lines)


def namedtuple_module_of(rng: random.Random) -> str:
    """A random plain module using typing.NamedTuple with defaults, Enum fields,
    tuple equality, indexing, unpacking, match/case, properties, and hazards."""
    style = rng.choice(["from", "import"])
    use_enum = rng.random() < 0.35
    two_types = rng.random() < 0.35
    lines = ["from typing import TYPE_CHECKING, Literal"]
    if style == "from":
        lines.append("from typing import NamedTuple")
    else:
        lines.append("import typing")
    if use_enum:
        lines.append("from enum import Enum")
    lines.append("")

    nt = "typing.NamedTuple" if style == "import" else "NamedTuple"
    if use_enum:
        lines += ["class Color(Enum):", "    RED = 1", "    BLUE = 2", ""]

    hazard = rng.random()
    mut_default = hazard < 0.02
    with_method = 0.02 <= hazard < 0.04
    lines += [f"class Point({nt}):", "    x: int = 0", "    y: int = 0"]
    if use_enum:
        lines.append("    c: Color = Color.RED")
    if mut_default:
        lines.append("    xs: list[int] = []")
    if with_method:
        lines += ["", "    def bump(self) -> int:", "        return self.x + 1"]
    lines.append("")

    if two_types:
        lines += [f"class Other({nt}):", "    a: int = 0", "    b: int = 0"]
        if use_enum:
            lines.append("    c: Color = Color.RED")
        lines.append("")

    use_set = not mut_default and rng.random() < 0.45
    use_opt = rng.random() < 0.35
    lines.append("p: Point = Point(0, 0)")
    if use_set:
        lines.append("seen: set[Point] = set()")
    if use_opt:
        lines.append("opt: Point | None = None")
    lines.append("")

    for i in range(rng.randint(1, 3)):
        globals_needed = ["p"]
        if use_opt:
            globals_needed.append("opt")
        body = [f"global {', '.join(globals_needed)}"]
        h = rng.random()
        if h < 0.02:
            body.append("p.x = k")
        elif h < 0.04:
            body.append("assert p.missing == 0")
        elif h < 0.06 and not mut_default and not use_enum:
            body += ["if len(p) == 2:", "    p = Point(p[0], k)"]
        else:
            choice = rng.choice(["move", "kw", "seen", "opt", "index", "unpack", "match"])
            if choice == "seen" and use_set:
                body.append("seen.add(Point(k, p.y))")
            elif choice == "opt" and use_opt:
                body.append("opt = None if opt == p else Point(k, 0)")
            elif choice == "kw":
                if use_enum:
                    body.append("p = Point(x=k, y=p.y, c=Color.BLUE if k else Color.RED)")
                else:
                    body.append("p = Point(x=k, y=p.y)")
            elif choice == "index":
                body.append("if p[0] < 2:")
                body.append("    p = Point(p[0] + k, p[1])")
            elif choice == "unpack":
                if use_enum:
                    body.append("a, b, c = p")
                    body.append("p = Point(b, k, c)")
                else:
                    body.append("a, b = p")
                    body.append("p = Point(b, k)")
            elif choice == "match":
                if use_enum:
                    body += [
                        "match p:",
                        "    case (0, y, c):",
                        "        p = Point(k, y, c)",
                        "    case (x, *rest):",
                        "        p = Point(x, k, rest[1])",
                    ]
                else:
                    body += [
                        "match p:",
                        "    case (0, y):",
                        "        p = Point(k, y)",
                        "    case (x, y):",
                        "        p = Point(x, k)",
                    ]
            else:
                body.append("if p.x < 2:")
                body.append("    p = Point(p.x + k, p.y)")
        if rng.random() < 0.35:
            if use_enum:
                checks = ["assert p.x <= 2", "assert p == Point(p.x, p.y, p.c)", "assert p == (p.x, p.y, p.c)", "assert len(p) == 3"]
                if two_types:
                    checks.append("assert p == Other(p.x, p.y, p.c)")
            else:
                checks = ["assert p.x <= 2", "assert p == Point(p.x, p.y)", "assert p == (p.x, p.y)", "assert p != [p.x, p.y]", "assert len(p) == 2"]
                if two_types:
                    checks.append("assert p == Other(p.x, p.y)")
            body.append(rng.choice(checks))
        text = "\n    ".join(body)
        lines += [f"def act{i}(k: Literal[0, 1]):", f"    {text}", ""]

    if rng.random() < 0.8:
        props = ["p.x <= 2", "p.x <= 1", "prime(p).x >= p.x", "prime(p).x <= p.x + 1", "p[0] <= 2"]
        if use_enum:
            props.append("p == (p.x, p.y, p.c)")
        else:
            props.append("p == (p.x, p.y)")
        if use_set:
            props.append("len(seen) <= 3")
        if use_opt:
            props.append("opt is None or opt.x <= 2")
        if two_types:
            props.append("p != Other(0, 0)" if not use_enum else "p != Other(0, 0, Color.RED)")
        lines += ["if TYPE_CHECKING:", "    from tanny import always, prime", ""]
        for i, pr_expr in enumerate(rng.sample(props, min(len(props), rng.randint(1, 2)))):
            lines.append(f"    p{i} = always({pr_expr})")
        if rng.random() < 0.35:
            lines.insert(-2 if lines[-2].startswith("    p0") else -1, "    from tanny import eventually, fair, leads_to")
            lines.append(f"    q = {rng.choice(['eventually(p.x == 1)', 'leads_to(p.x == 0, p.x == 1)'])}")
            if rng.random() < 0.5:
                lines.append("    fair(act0)")
        lines.append("")
    return "\n".join(lines)


def helper_module_of(rng: random.Random) -> str:
    """A random plain module exercising helpers without return or parameter hints."""
    with_class = rng.random() < 0.35
    with_enum = rng.random() < 0.35
    with_list = rng.random() < 0.25
    with_fallthrough = rng.random() < 0.35
    probe = rng.random() < 0.08
    lines = ["from typing import TYPE_CHECKING, Literal"]
    if with_enum:
        lines += [
            "from enum import Enum",
            "",
            "class Color(Enum):",
            "    RED = 1",
            "    GREEN = 2",
            "",
        ]
    else:
        lines.append("")
    if with_class:
        lines += [
            "class Counter:",
            "    def __init__(self) -> None:",
            "        self.a = 0",
            "        self.b = 0",
            "    def _total(self, extra):",
            "        return self.a + self.b + extra",
            "    def bump(self):",
            "        if self._total(1) <= 2:",
            "            self.a += 1",
            "",
            "c = Counter()",
            "",
        ]
    lines.append(f"n = {rng.choice([0, 1])}")
    if with_enum:
        lines.append(f"col = Color.{rng.choice(['RED', 'GREEN'])}")
    if with_list:
        lines.append("items: list[int] = []")
    if with_fallthrough:
        lines.append("opt: int | None = None")
    lines.append("")

    # helpers without return hints (and often without parameter hints)
    lines += [
        "def _id(v):",
        "    return v",
        "",
    ]
    if rng.random() < 0.5:
        lines += [
            "def _next(x):",
            "    return (x + 1) % 3",
            "",
        ]
    else:
        lines += [
            "def _next(x: int):",
            "    return _id((x + 1) % 3)",
            "",
        ]
    if with_fallthrough:
        lines += [
            "def _maybe(x):",
            "    if x > 0:",
            "        return x",
            "",
        ]
    if with_enum:
        lines += [
            "def _flip(x):",
            "    if x == Color.RED:",
            "        return Color.GREEN",
            "    return Color.RED",
            "",
        ]
    if probe:
        kind = rng.choice(["recursive", "kwonly", "alias_ret", "alias_mut", "mut_arg"])
        if kind == "recursive":
            lines += ["def _rec(k):", "    if k <= 0:", "        return 0", "    return _rec(k - 1)", ""]
        elif kind == "kwonly":
            lines += ["def _kw(*, x: int):", "    return x + 1", ""]
        elif kind == "mut_arg":
            lines += ["def _push(xs):", "    xs.append(1)", "    return len(xs)", ""]
    else:
        kind = None

    n_acts = rng.randint(1, 3)
    for i in range(n_acts):
        p_ty = rng.choice(["bool", "Literal[0, 1, 2]"] + (["Color"] if with_enum else []))
        globs = ["n"] + (["col"] if with_enum else []) + (["opt"] if with_fallthrough else [])
        body = [f"global {', '.join(globs)}"]
        if kind and i == 0:
            if kind == "recursive":
                body.append("n = _rec(2)")
            elif kind == "kwonly":
                body.append("n = _kw(1)")
            elif kind == "mut_arg" and with_list:
                body.append("n = _push(items)")
            elif kind == "alias_ret" and with_list:
                body += ["y = _id(items)", "y.append(1)", "assert len(items) == 0"]
            elif kind == "alias_mut" and with_list:
                body += ["y = _id(items)", "items.append(1)", "assert len(y) == 0"]
            else:
                body.append("n = _next(n)")
        else:
            choice = rng.choice(
                ["step", "id_step"]
                + (["flip"] if with_enum else [])
                + (["maybe"] if with_fallthrough else [])
                + (["cls"] if with_class else [])
            )
            if choice == "step":
                body.append("n = _next(n)")
            elif choice == "id_step":
                if p_ty == "Literal[0, 1, 2]":
                    body.append("n = _id(x)")
                else:
                    body.append("n = _id(_next(n))")
            elif choice == "flip":
                body.append("col = _flip(_id(col))")
            elif choice == "maybe":
                body.append("opt = _maybe(_id(n))")
            elif choice == "cls":
                body += ["if c._total(1) <= 2:", "    c.b += 1"]
        if rng.random() < 0.35:
            body.append(rng.choice(["assert _id(n) <= 2", "assert _id(n) <= 1", "assert _id(n) >= 0"]))
        text = "\n    ".join(body)
        lines += [f"def act{i}(x: {p_ty}):", f"    {text}", ""]

    if rng.random() < 0.8:
        props = [
            "_id(n) <= 2",
            "_id(n) <= 1",
            "_next(n) >= 0",
            "prime(n) >= 0",
            "prime(n) - n <= 1",
        ]
        if with_enum:
            props.append("_id(col) in (Color.RED, Color.GREEN)")
        if with_class:
            props.append("c._total(0) <= 2")
        if with_fallthrough:
            props.append("opt is None or opt in (1, 2)")
        lines += ["if TYPE_CHECKING:", "    from tanny import always, prime", ""]
        for i, p in enumerate(rng.sample(props, min(len(props), rng.randint(1, 2)))):
            lines.append(f"    p{i} = always({p})")
        if rng.random() < 0.45:
            lines.insert(-2 if lines[-2].startswith("    p0") else -1, "    from tanny import eventually, fair, leads_to, strong_fair")
            live_form = rng.choice(["eventually(_id(n) == 2)", "leads_to(n == 0, _id(n) == 2)"])
            lines.append(f"    q = {live_form}")
            if rng.random() < 0.5:
                op = rng.choice(["fair", "strong_fair"])
                lines.append(f"    {op}(act0)")
        lines.append("")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("tanny")
    parser.add_argument("--runs", type=int, default=1500)
    parser.add_argument("--seed", type=int, default=1)
    args = parser.parse_args()
    exe = str(Path(args.tanny).resolve())
    bad = 0
    models = sorted((ROOT / "tests/plain").glob("*.py"))
    for path in models:
        expected = re.search(r"Expected:\s*\n\s*(.+)", path.read_text()).group(1).strip()
        why, got = differs(exe, path)
        if why or not got.startswith(expected):
            bad += 1
            print(f"{path.name}: expected {expected}. {why or 'Tanny says ' + got}")
    rng = random.Random(args.seed)
    tally: dict[str, int] = {}
    with tempfile.TemporaryDirectory() as tmp:
        sources = [
            rng.choice(
                (
                    module_of,
                    class_of,
                    object_module_of,
                    enum_module_of,
                    dataclass_module_of,
                    match_module_of,
                    helper_module_of,
                    namedtuple_module_of,
                )
            )(rng)
            for _ in range(args.runs)
        ]
        paths = [Path(tmp) / str(i) / "model.py" for i in range(args.runs)]
        for path, source in zip(paths, sources):
            path.parent.mkdir()
            path.write_text(source)
        results = list(concurrent.futures.ProcessPoolExecutor().map(differs, [exe] * args.runs, paths, chunksize=4))
        for i, (source, (why, got)) in enumerate(zip(sources, results)):
            tally[got] = tally.get(got, 0) + 1
            if why:
                bad += 1
                if bad <= 8:
                    print(f"--- random module {i}, seed {args.seed}: {why}\n{source}")
    for k, n in sorted(tally.items(), key=lambda kv: -kv[1])[:20]:
        print(f"{n:6d}  {k}")
    print(f"{len(models)} models, {args.runs} random modules, {bad} differ")
    with_property = [got for source, (_, got) in zip(sources, results) if "always(" in source]
    # a run that only refuses or only passes would say nothing
    few = [v for v in ("PASS", "FAIL") if sum(n for k, n in tally.items() if k.startswith(v)) < args.runs // 10]
    if sum(n for k, n in tally.items() if k.startswith("ERROR")) > args.runs // 4:
        few.append("real checks")
    over_time = [got for source, got in zip(sources, (g for _, g in results)) if "    q = " in source]
    if sum(got.startswith("PASS") for got in over_time) < args.runs // 200:
        few.append("PASS with a property over time")
    for v, floor in (("PASS", 50), ("FAIL invariant", 100), ("FAIL action-invariant", 100), ("FAIL property", 100)):
        if sum(got.startswith(v) for got in with_property) < args.runs // floor:
            few.append(f"{v} with a property")
    if few:
        print(f"too few {' and '.join(few)}")
    return 1 if bad or few else 0


if __name__ == "__main__":
    sys.exit(main())

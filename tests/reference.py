"""A reference checker: temporal-typing's semantics, by running the Python.

    python3 tests/reference.py FILE MODEL

tanny translates Python to TLA⁺ and says what TLA⁺ means. This checker
shares nothing with it: it imports the file, builds each state as an instance
of the class, runs each action's body in CPython, and explores the states
breadth-first, as TLC does, checking what semantics.md says to check. Python
is the oracle of Python's meaning.

It reads the model with temporal-typing's own front-end, for the domains,
frames and constants. A call by contract runs each result its contract
allows, the body run again for each, as a model checker branches. It gives
up (`Skip`) on what it does not check:
properties, fairness, refinement, symmetry, predicate-only actions and an
`Init` it cannot enumerate. What it checks it checks exactly.
"""

from __future__ import annotations

import ast
import copy
import dataclasses
import importlib.util
import linecache
import signal
import sys
import traceback
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import temporal_typing
from temporal_typing import ModelValue
from temporal_typing.frontend import load
from temporal_typing.frontend.ir import Contract, ContractCall, FunctionValue, ModelValueRef

BODY_SECONDS = 2
MAX_STATES = 20000


class Skip(Exception):
    """What the reference does not check."""


class Timeout(Exception):
    pass


@dataclass
class Event:
    """A verdict other than PASS: ``kind`` and ``name`` as tanny gives them,
    and the trace to it, a list of (action label, state key)."""

    kind: str
    name: str
    detail: str = ""


@dataclass
class Result:
    verdict: str  # PASS, FAIL or ERROR
    kind: str | None = None
    name: str | None = None
    distinct: int = 0
    # every event of the first round with any, each (kind, name, trace length)
    first: set[tuple[str, str, int]] = field(default_factory=set)
    states: set[Any] = field(default_factory=set)


# -- values -----------------------------------------------------------------


def key(v: Any) -> Any:
    """A value as TLA⁺ sees it: what two states share when they are one.
    A function whose domain is 1..n is the sequence of its values."""
    if isinstance(v, bool):
        return ("bool", v)
    if isinstance(v, int):
        return v
    if isinstance(v, str):
        return ("str", v)
    if v is None:
        return ("none",)
    if isinstance(v, ModelValue):
        return ("mv", type(v).__name__, v.name)
    if isinstance(v, (tuple, list)):
        return ("seq", tuple(key(x) for x in v))
    if isinstance(v, (set, frozenset)):
        return ("set", frozenset(key(x) for x in v))
    if isinstance(v, dict):
        ks = [key(k) for k in v]
        if all(type(k) is int for k in ks) and sorted(ks) == list(range(1, len(ks) + 1)):
            return ("seq", tuple(key(v[k]) for k in sorted(v)))
        return ("fn", frozenset((key(k), key(x)) for k, x in v.items()))
    raise Skip(f"a value of type {type(v).__name__}")


# -- loading ----------------------------------------------------------------


def import_file(path: Path) -> Any:
    name = f"_reference_{abs(hash(str(path)))}"
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    sys.path.insert(0, str(path.parent))
    try:
        # statement by statement: a model the front-end refuses may raise
        # as it is built, and its neighbours are still to be checked
        tree = ast.parse(path.read_text(encoding="utf-8"), str(path))
        for stmt in tree.body:
            code = compile(ast.Module([stmt], []), str(path), "exec")
            try:
                exec(code, module.__dict__)
            except Exception:
                pass
    finally:
        sys.path.remove(str(path.parent))
    return module


class Primes(ast.NodeTransformer):
    """``prime(s.x)`` as ``__post__.x``; ``unchanged(s.x, ...)`` as equality:
    temporal_typing's operators by what the module's names are bound to."""

    def __init__(self, state: str, names: dict[str, Any]) -> None:
        self.state = state
        self.names = names

    def is_call(self, node: ast.expr, name: str) -> bool:
        f = node.func if isinstance(node, ast.Call) else None
        if isinstance(f, ast.Name):
            return self.names.get(f.id) is getattr(temporal_typing, name, None)
        return isinstance(f, ast.Attribute) and f.attr == name

    def var(self, node: ast.expr) -> str:
        if isinstance(node, ast.Attribute) and isinstance(node.value, ast.Name) and node.value.id == self.state:
            return node.attr
        raise Skip("prime of what is not a variable")

    def post(self, name: str) -> ast.expr:
        return ast.Attribute(ast.Name("__post__", ast.Load()), name, ast.Load())

    def visit_Call(self, node: ast.Call) -> ast.expr:
        if self.is_call(node, "prime"):
            return self.post(self.var(node.args[0]))
        if self.is_call(node, "implies"):
            a, b = (self.visit(x) for x in node.args)
            return ast.BoolOp(ast.Or(), [ast.UnaryOp(ast.Not(), a), b])
        if self.is_call(node, "unchanged"):
            eqs = [
                ast.Compare(self.post(self.var(a)), [ast.Eq()], [ast.Attribute(ast.Name(self.state, ast.Load()), self.var(a), ast.Load())])
                for a in node.args
            ]
            return ast.BoolOp(ast.And(), eqs) if len(eqs) > 1 else eqs[0]
        for name in ("enabled", "always", "eventually", "leads_to", "weak_fairness", "strong_fairness", "choose"):
            if self.is_call(node, name):
                raise Skip(f"{name} in a predicate")
        return self.generic_visit(node)


class Program:
    def __init__(self, path: Path, model_name: str) -> None:
        self.program = load([str(path)])
        models = [m for m in self.program.models if m.name == model_name]
        if not models:
            raise Skip(f"no model {model_name}")
        self.model = models[0]
        self.path = path
        errors = self.program.errors_of(self.model)
        self.error = errors[0].code if errors else None
        if self.error:
            return
        self.module = import_file(path)
        self.sorts: dict[str, type] = {}

    def predicate(self, pred: Any) -> Any:
        """A compiled predicate: called with its own parameters, by name, and
        ``__post__``, the state after the step."""
        node = copy.deepcopy(pred.node)
        globals_ = self.globals(pred.module)
        if isinstance(node, ast.Lambda):
            state = node.args.args[0].arg if node.args.args else ""
            node = Primes(state, globals_).visit(node)
            node.args.args.append(ast.arg("__post__"))
            node.args.defaults = []
            expr = ast.fix_missing_locations(ast.Expression(node))
            return eval(compile(expr, str(self.path), "eval"), globals_)
        state = node.args.args[0].arg if node.args.args else ""
        node = Primes(state, globals_).visit(node)
        node.args.args.append(ast.arg("__post__"))
        node.name = "__predicate__"
        node.decorator_list = []
        mod = ast.fix_missing_locations(ast.Module([node], []))
        scope = dict(globals_)
        exec(compile(mod, str(self.path), "exec"), scope)
        return scope["__predicate__"]

    def globals(self, module: str) -> dict[str, Any]:
        if module != self.model.qualname.rsplit(".", 1)[0]:
            mod = sys.modules.get(module)
            if mod is None:
                raise Skip(f"a predicate of another module, {module}")
            return mod.__dict__
        return self.module.__dict__

    def value(self, v: Any) -> Any:
        """A front-end value as the Python value it stands for."""
        if isinstance(v, ModelValueRef):
            sort = getattr(self.module, v.sort.rsplit(".", 1)[-1], None)
            if sort is None:
                raise Skip(f"model value sort {v.sort}")
            return sort(v.name)
        if isinstance(v, FunctionValue):
            return {self.value(k): self.value(x) for k, x in v.items}
        if isinstance(v, tuple):
            return tuple(self.value(x) for x in v)
        if isinstance(v, list):
            return [self.value(x) for x in v]
        if isinstance(v, frozenset):
            return frozenset(self.value(x) for x in v)
        if isinstance(v, set):
            return {self.value(x) for x in v}
        return v


def call(pred: Any, names: dict[str, Any], post: Any = None) -> Any:
    params = [p for p in pred.__code__.co_varnames[: pred.__code__.co_argcount] if p != "__post__"]
    return pred(*[names[p] for p in params], post)


class Raised(Exception):
    """A body's ``raise``: the call fails, and there is no next state."""


class Failed(Exception):
    """A runtime error, or an ``assert`` that does not hold: a FAIL; ``name``
    the function a call by contract failed at, else the action's."""

    def __init__(self, kind: str, detail: str, name: str = "") -> None:
        self.kind, self.detail, self.name = kind, detail, name
        self.action = ""
        self.label = ""


class Choices:
    """The results a run of a body takes at its calls by contract: ``prefix``,
    then the first of each; ``rest`` gives the runs that take the others."""

    def __init__(self, prefix: list[int]) -> None:
        self.prefix = prefix
        self.taken: list[int] = []
        self.counts: list[int] = []

    def pick(self, n: int) -> int:
        i = len(self.taken)
        self.taken.append(self.prefix[i] if i < len(self.prefix) else 0)
        self.counts.append(n)
        return self.taken[-1]

    def rest(self) -> list[list[int]]:
        return [self.taken[:i] + [k] for i in range(len(self.prefix), len(self.taken)) for k in range(1, self.counts[i])]


def alarm(_signum: int, _frame: Any) -> None:
    raise Timeout()


signal.signal(signal.SIGALRM, alarm)


def run(f: Any, *args: Any) -> Any:
    """Run user code, sorting how it stops: a value, Raised or Failed."""
    signal.setitimer(signal.ITIMER_REAL, BODY_SECONDS)
    try:
        return f(*args)
    except Timeout:
        raise Failed("runtime", "the code has not stopped") from None
    except (Skip, Raised, Failed, MemoryError):
        raise
    except Exception as e:
        tb = e.__traceback__
        while tb and tb.tb_next:
            tb = tb.tb_next
        line = ""
        if tb and "temporal_typing" not in tb.tb_frame.f_code.co_filename:
            line = linecache.getline(tb.tb_frame.f_code.co_filename, tb.tb_lineno).strip()
        if isinstance(e, AssertionError) and line.startswith("assert"):
            raise Failed("assertion", str(tb.tb_lineno if tb else 0)) from None
        if line.startswith("raise"):
            raise Raised() from None
        if isinstance(e, RecursionError):
            raise Failed("runtime", "the code has not stopped") from None
        raise Failed("runtime", f"{type(e).__name__}: {e}") from None
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)


# -- checking ---------------------------------------------------------------


class Checker:
    def __init__(self, p: Program) -> None:
        self.p = p
        m = p.model
        self.m = m
        spec = m.spec
        if m.properties:
            raise Skip("properties")
        if m.symmetry:
            raise Skip("symmetry")
        self.spec = spec
        self.cls = getattr(p.module, spec.name, None)
        if self.cls is None:
            raise Skip(f"class {spec.name} not at module level")
        if spec.refinements:
            raise Skip("refinement")
        if any(c.kind == "Fairness" for c in spec.clauses.values()):
            raise Skip("fairness")
        self.vars = list(spec.variables)
        self.constants = {}
        for name, f in spec.constants.items():
            self.constants[name] = p.value(m.constants[name]) if name in m.constants else self.default(name, f)
        self.actions = [spec.actions[a] for a in m.actions]
        for a in self.actions:
            if a.body is None:
                raise Skip("an action with no body")
        self.compiled: dict[int, Any] = {}
        self.covers = [c for c in spec.clauses.values() if c.kind == "Cover"]
        # the action bodies and the methods they call: where a call is by contract
        bodies = [getattr(self.cls, a.name) for a in self.actions]
        bodies += [getattr(self.cls, o.name) for o in spec.operators.values() if not o.is_pure and not o.is_property]
        self.bodies = {f.__code__ for f in bodies}
        self.namespaces = list({id(f.__globals__): f.__globals__ for f in bodies}.values())
        self.choices = Choices([])

    def by_contract(self, c: ContractCall) -> Any:
        """What stands for ``c``'s function: in an action's body its contract,
        elsewhere its body."""
        f = c.contract
        real = stood_for(f.stands_for) if f.stands_for else self.p.globals(f.module)[f.name]

        def stand_in(*args: Any) -> Any:
            caller = sys._getframe(1)
            while caller.f_code.co_name.startswith("<"):  # a generator expression's frame
                caller = caller.f_back or caller
            if caller.f_code not in self.bodies:
                return real(*args)
            names = dict(zip((p.name for p in f.params), args, strict=True))
            pre = all(self.true(w, {w.params[0]: names[p.name]}) for p in f.params for w in p.type.wheres)
            if not (pre and all(self.true(r, names) for r in f.requires)):
                raise Failed("precondition", f"{f.name}{args!r}", f.name)
            results = [
                v
                for v in map(self.p.value, c.domains["return"])
                if all(self.true(w, {w.params[0]: v}) for w in f.returns.wheres)
                and all(self.true(e, {**names, "result": v}) for e in f.ensures)
            ]
            if not results:
                raise Failed("contract", "no value of the return type's domain satisfies its postconditions", f.name)
            return copy.deepcopy(results[self.choices.pick(len(results))])

        return real, stand_in

    def pred(self, pred: Any) -> Any:
        if id(pred) not in self.compiled:
            self.compiled[id(pred)] = self.p.predicate(pred)
        return self.compiled[id(pred)]

    def default(self, name: str, f: Any) -> Any:
        """A variable's default, as Python makes it: the front-end's value
        holds a list as a tuple."""
        if dataclasses.is_dataclass(self.cls):
            for d in dataclasses.fields(self.cls):
                if d.name == name and d.default is not dataclasses.MISSING:
                    return d.default
                if d.name == name and d.default_factory is not dataclasses.MISSING:
                    return d.default_factory()
        return self.p.value(f.default)

    def instance(self, values: dict[str, Any]) -> Any:
        obj = self.cls.__new__(self.cls)
        for k, v in self.constants.items():
            object.__setattr__(obj, k, v)
        for k, v in values.items():
            object.__setattr__(obj, k, copy.deepcopy(v))
        return obj

    def values(self, obj: Any) -> dict[str, Any]:
        return {v: getattr(obj, v) for v in self.vars}

    def state_key(self, obj: Any) -> tuple[Any, ...]:
        return tuple(key(getattr(obj, v)) for v in self.vars)

    def holds(self, pred: Any, names: dict[str, Any], post: Any = None) -> bool:
        return bool(run(call, self.pred(pred), names, post))

    def true(self, pred: Any, names: dict[str, Any]) -> bool:
        """``holds``, inside a body's run, whose time limit it keeps."""
        return bool(call(self.pred(pred), names))

    def init_states(self) -> list[Any]:
        clauses = [c for c in self.spec.clauses.values() if c.kind == "Init"]
        candidates: dict[str, list[Any]] = {}
        for v, f in self.spec.variables.items():
            mentioned = any(mentions(c.predicate.node, v) for c in clauses)
            if not mentioned:
                if not f.has_default:
                    raise Skip(f"no value for {v}")
                candidates[v] = [self.default(v, f)]
            else:
                candidates[v] = init_candidates(self, clauses, v)
        states = [{}]
        for v in self.vars:
            states = [dict(s, **{v: x}) for s in states for x in candidates[v]]
        out = []
        for s in states:
            obj = self.instance(s)
            if all(self.holds(c.predicate, {c.predicate.params[0]: obj}) for c in clauses):
                out.append(obj)
        return out

    def steps(self, obj: Any) -> tuple[list[tuple[str, Any]], list[Failed]]:
        """Each enabled step from ``obj``, (label, successor), and each step
        that fails."""
        out = []
        failed = []
        for a in self.actions:
            for args in arguments(self, a):
                label = f"{a.name}({', '.join(f'{k}={v!r}' for k, v in args.items())})"
                names = dict(args)
                try:
                    if not all(self.holds(r, {r.params[0]: obj, **names}) for r in a.requires):
                        continue
                except Failed as f:
                    f.action, f.label = a.name, label
                    failed.append(f)
                    continue
                runs = [[]]  # a run for each result the calls by contract take
                while runs:
                    self.choices = Choices(runs.pop())
                    try:
                        post = self.step(obj, a, names)
                        if post is not None:
                            out.append((label, post))
                    except Failed as f:
                        f.action, f.label = a.name, label
                        failed.append(f)
                    runs += self.choices.rest()
        return out, failed

    def step(self, obj: Any, a: Any, names: dict[str, Any]) -> Any:
        """The state ``a`` takes ``obj`` to with the arguments ``names``, as
        ``self.choices`` takes its calls by contract; None when it raises."""
        post = self.instance(self.values(obj))
        try:
            result = run(getattr(post, a.name), *names.values())
        except Raised:
            return None
        for v in self.vars:
            if v not in a.frame and key(getattr(post, v)) != key(getattr(obj, v)):
                raise Failed("conformance", f"frame {v}")
        ghosts(self, a, obj, post, names)
        s = a.predicate.params[0] if a.predicate else "s"
        if a.predicate and not self.holds(a.predicate, {s: obj, **names}, post):
            raise Failed("conformance", "predicate")
        for e in a.ensures:
            if not self.holds(e, {e.params[0]: obj, **names, "result": result}, post):
                raise Failed("conformance", "ensures")
        for w in a.returns.wheres:
            if not self.holds(w, {w.params[0]: result}):
                raise Failed("conformance", "result")
        return post

    def violated(self, obj: Any) -> list[tuple[str, str]]:
        """The invariants ``obj`` breaks, as (kind, name)."""
        out = []
        for name in self.m.invariants:
            c = self.spec.clauses[name]
            if c.kind != "Invariant":
                continue
            try:
                if not self.holds(c.predicate, {c.predicate.params[0]: obj}):
                    out.append(("invariant", name))
            except Failed:
                out.append(("runtime", ""))
        for v, f in self.spec.variables.items():
            for w in f.type.wheres:
                if not self.holds(w, {w.params[0]: getattr(obj, v)}):
                    out.append(("invariant", v))
        return out

    def action_violated(self, pre: Any, post: Any) -> list[tuple[str, str]]:
        if self.state_key(pre) == self.state_key(post):
            return []
        out = []
        for name in self.m.invariants:
            c = self.spec.clauses[name]
            if c.kind != "ActionInvariant":
                continue
            try:
                if not self.holds(c.predicate, {c.predicate.params[0]: pre}, post):
                    out.append(("action-invariant", name))
            except Failed:
                out.append(("runtime", ""))
        return out

    def cover(self, obj: Any, covered: set[str]) -> bool:
        """Add the covers ``obj`` satisfies to ``covered``; whether evaluating one fails."""
        for c in self.covers:
            try:
                if self.holds(c.predicate, {c.predicate.params[0]: obj}):
                    covered.add(c.name)
            except Failed:
                return True
        return False

    def in_model(self, obj: Any, pre: Any = None) -> bool | None:
        """Whether the constraints keep a state, reached from ``pre``; None
        when one fails. TLC evaluates them on each step, into a state it
        has seen too, and a failure is a runtime error there."""
        s, a = self.m.state_constraint, self.m.action_constraint
        try:
            return ((s is None or self.holds(s, {s.params[0]: obj}))
                    and (a is None or pre is None or self.holds(a, {a.params[0]: pre}, obj)))
        except Failed:
            return None

    def assumptions(self) -> list[tuple[str, str]]:
        obj = self.instance({})
        out = []
        for name, c in self.spec.clauses.items():
            if c.kind == "Assume" and not self.holds(c.predicate, {c.predicate.params[0]: obj}):
                out.append(("assumption", name))
        for name, f in self.spec.constants.items():
            for w in f.type.wheres:
                if not self.holds(w, {w.params[0]: self.constants[name]}):
                    out.append(("assumption", ""))
        return out

    def check(self) -> Result:
        for c in self.m.by_contract:
            if c.contract.opaque:
                continue  # trusted, not checked
            r = check_contract(self.p, c.contract, c.domains)
            if r.verdict != "PASS":
                return r
        stand_ins = [self.by_contract(c) for c in self.m.by_contract]
        swapped = [(ns, k, v) for ns in self.namespaces for k, v in ns.items() for real, _ in stand_ins if v is real]
        # each function in its own module too, as a body calls it there: library.parse_count, json.loads
        owners = [
            (vars(importlib.import_module(c.contract.stands_for.rpartition(".")[0])), c.contract.stands_for.rpartition(".")[2], real)
            if c.contract.stands_for
            else (self.p.globals(c.contract.module), c.contract.name, real)
            for c, (real, _) in zip(self.m.by_contract, stand_ins, strict=True)
        ]
        swapped += [(ns, k, v) for ns, k, v in owners if ns.get(k) is v and not any(ns is n and k == j for n, j, _ in swapped)]
        for ns, k, v in swapped:
            ns[k] = next(s for real, s in stand_ins if real is v)
        try:
            return self.search()
        finally:
            for ns, k, v in swapped:
                ns[k] = v

    def search(self) -> Result:
        bad = self.assumptions()
        if bad:
            return Result("FAIL", bad[0][0], bad[0][1], first={(k, n, 0) for k, n in bad})
        # As TLC does: a state or step the constraints exclude is checked, but
        # neither counted nor explored; a state whose every step they exclude
        # is not deadlocked.
        seen: dict[Any, int] = {}
        frontier = []
        events: set[tuple[str, str, int]] = set()
        covered: set[str] = set()  # the covers a state kept satisfies
        for obj in self.init_states():
            events |= {(kind, name, 1) for kind, name in self.violated(obj)}
            k = self.state_key(obj)
            kept = self.in_model(obj)
            if kept is None:
                events.add(("runtime", "", 1))
            if not kept or k in seen:
                continue
            seen[k] = 0
            frontier.append(obj)
            if self.cover(obj, covered):
                events.add(("runtime", "", 1))
        if events:
            return self.fail(events, seen)
        if not frontier:
            return Result("ERROR", "vacuous", "")
        depth = 0
        while frontier:
            depth += 1
            nxt = []
            for obj in frontier:
                steps, failed = self.steps(obj)
                events |= {(f.kind, f.name or f.action, depth) for f in failed}
                if not steps and not failed and self.m.check_deadlock:
                    events.add(("deadlock", "", depth))
                for _label, post in steps:
                    events |= {(k, n, depth + 1) for k, n in self.action_violated(obj, post)}
                    kept = self.in_model(post, obj)
                    if kept is None:
                        events.add(("runtime", "", depth + 1))
                    k = self.state_key(post)
                    if k in seen:
                        continue
                    events |= {(kind, name, depth + 1) for kind, name in self.violated(post)}
                    if not kept:
                        continue
                    seen[k] = depth
                    if len(seen) > MAX_STATES:
                        raise Skip("too many states")
                    nxt.append(post)
                    if self.cover(post, covered):
                        events.add(("runtime", "", depth + 1))
            if events:
                return self.fail(events, seen)
            frontier = nxt
        # a Cover is decided once the search is complete with no other failure
        missing = [c.name for c in self.covers if c.name not in covered]
        if missing:
            return Result("FAIL", "cover", missing[0], distinct=len(seen), first={("cover", n, 0) for n in missing})
        return Result("PASS", distinct=len(seen), states=set(seen))

    def fail(self, events: set[tuple[str, str, int]], seen: dict[Any, int]) -> Result:
        kind, name, _ = sorted(events)[0]
        return Result("FAIL", kind, name, distinct=len(seen), first=events)


def mentions(node: ast.AST, var: str) -> bool:
    return any(isinstance(n, ast.Attribute) and n.attr == var for n in ast.walk(node))


def init_candidates(c: Checker, clauses: list[Any], var: str) -> list[Any]:
    """The values an Init clause gives ``var``: from its conjuncts
    ``s.var == e`` and ``s.var in e``, with ``e`` over constants alone."""
    out: list[Any] = []
    for clause in clauses:
        node = clause.predicate.node
        if not isinstance(node, ast.Lambda):
            raise Skip("an Init function")
        state = node.args.args[0].arg
        parts = node.body.values if isinstance(node.body, ast.BoolOp) and isinstance(node.body.op, ast.And) else [node.body]
        for e in parts:
            if not (isinstance(e, ast.Compare) and len(e.ops) == 1):
                continue
            left = e.left
            if not (isinstance(left, ast.Attribute) and left.attr == var and isinstance(left.value, ast.Name) and left.value.id == state):
                continue
            if any(isinstance(n, ast.Attribute) and isinstance(n.value, ast.Name) and n.value.id == state and n.attr in c.vars
                   for n in ast.walk(e.comparators[0])):
                continue
            lam = ast.fix_missing_locations(ast.Expression(ast.Lambda(node.args, e.comparators[0])))
            f = eval(compile(lam, "<init>", "eval"), c.p.globals(clause.predicate.module))
            value = f(c.instance({}))
            if isinstance(e.ops[0], ast.Eq):
                out.append(value)
            elif isinstance(e.ops[0], ast.In):
                out.extend(value)
    if not out:
        raise Skip(f"an Init that does not enumerate {var}")
    return out


def arguments(c: Checker, a: Any) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = [{}]
    for p in a.params:
        values = [c.p.value(v) for v in c.m.domains[f"{a.name}.{p.name}"]]
        values = [v for v in values if all(c.holds(w, {w.params[0]: v}) for w in p.type.wheres)]
        out = [dict(args, **{p.name: v}) for args in out for v in values]
    return out


def ghosts(c: Checker, a: Any, pre: Any, post: Any, names: dict[str, Any]) -> None:
    """A ghost in the frame the body does not write takes the value the
    predicate gives it: each conjunct ``prime(s.g) == e``."""
    if not a.predicate:
        return
    node = a.predicate.node
    if not isinstance(node, ast.Lambda):
        return
    state = node.args.args[0].arg
    parts = node.body.values if isinstance(node.body, ast.BoolOp) and isinstance(node.body.op, ast.And) else [node.body]
    for e in parts:
        if not (isinstance(e, ast.Compare) and len(e.ops) == 1 and isinstance(e.ops[0], ast.Eq)):
            continue
        left = e.left
        if not (isinstance(left, ast.Call) and getattr(left.func, "id", getattr(left.func, "attr", "")) == "prime"):
            continue
        g = left.args[0].attr if isinstance(left.args[0], ast.Attribute) else None
        f = c.spec.variables.get(g) if g else None
        if f is None or f.role != "ghost" or g not in a.frame:
            continue
        if key(getattr(post, g)) != key(getattr(pre, g)):
            continue  # the body wrote it
        scope = c.p.globals(a.predicate.module)
        lam = ast.Expression(Primes(state, scope).visit(ast.Lambda(copy.deepcopy(node.args), copy.deepcopy(e.comparators[0]))))
        lam.body.args.args.append(ast.arg("__post__"))
        lam = ast.fix_missing_locations(lam)
        f = eval(compile(lam, "<ghost>", "eval"), scope)
        object.__setattr__(post, g, run(call, f, {state: pre, **names}, post))


def stood_for(qualname: str) -> Any:
    """The function of a module the front-end does not read that ``qualname`` names, as ``json.loads``."""
    owner, _, name = qualname.rpartition(".")
    return getattr(importlib.import_module(owner), name)


def check_contract(p: Program, f: Contract, domains: Any) -> Result:
    """The verdict of ``f``'s contract over ``domains``, by parameter name."""
    fn = p.globals(f.module)[f.name]
    tuples: list[dict[str, Any]] = [{}]
    for param in f.params:
        values = [p.value(v) for v in domains[param.name]]
        try:
            values = [v for v in values if all(bool(run(call, p.predicate(w), {w.params[0]: v})) for w in param.type.wheres)]
        except Failed as e:  # a Where that raises on the domain
            return Result("FAIL", e.kind, "", first={(e.kind, "", 1)})
        tuples = [dict(t, **{param.name: v}) for t in tuples for v in values]
    if not tuples:
        return Result("ERROR", "vacuous", "")
    events = set()
    for args in tuples:
        try:
            if not all(bool(run(call, p.predicate(r), args)) for r in f.requires):
                continue
            try:
                result = run(fn, *args.values())
            except Raised:
                events.add(("contract", f.name, 1))
                continue
            ok = all(bool(run(call, p.predicate(e), {**args, "result": result})) for e in f.ensures)
            ok = ok and all(bool(run(call, p.predicate(w), {w.params[0]: result})) for w in f.returns.wheres)
            if not ok:
                events.add(("contract", f.name, 1))
        except Failed as e:
            events.add((e.kind, f.name if e.kind == "assertion" else "", 1))
    if events:
        kind, name, _ = sorted(events)[0]
        return Result("FAIL", kind, name, distinct=len(tuples), first=events)
    return Result("PASS", distinct=len(tuples))


def check(path: Path, model: str) -> Result:
    """The verdict temporal-typing's semantics give ``model``; Skip when
    the reference cannot say."""
    p = Program(path, model)
    if p.error:
        return Result("ERROR", p.error)
    if isinstance(p.model.spec, Contract):
        return check_contract(p, p.model.spec, p.model.domains)
    return Checker(p).check()


def main(argv: list[str]) -> int:
    try:
        r = check(Path(argv[0]), argv[1])
    except Skip as s:
        print(f"SKIP {s}")
        return 0
    except Exception:
        traceback.print_exc()
        return 2
    print(r.verdict, r.kind or "", r.name or "", f"{r.distinct} states", sorted(r.first))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

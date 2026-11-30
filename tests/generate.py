"""Random specifications in the Python checker.md §4 accepts.

    python3 tests/generate.py SEED      # print one

`spec(rng)` gives the source of a module with one specification and its
model, or a contract and its model, named `model`. Every expression is
typed, so what it generates is Python a checker must accept or refuse
cleanly, and weighted to where Python and TLA⁺ part: floor division and
modulo of negatives, slices and negative indices, iteration order, runtime
errors, `raise` and `assert`. Every variable is bounded by the model's
state constraint, so every model is finite.
"""

from __future__ import annotations

import random
import sys

INT, BOOL, TUPLE, LIST, FSET, SET, DICT = "int", "bool", "tuple[int, ...]", "list[int]", "frozenset[int]", "set[int]", "dict[int, int]"
SEQS = (TUPLE, LIST)
SETS = (FSET, SET)
TYPES = (INT, INT, BOOL, TUPLE, LIST, FSET, SET, DICT)
# names Python allows and TLA⁺ or tanny's translation also use
NAMES = ("Init", "Next", "vars", "Spec", "Cur", "TRUE", "IF", "LET", "Len", "None_", "q1", "k2", "x3", "w", "r", "st0", "o")
BOUND = 3  # every int in a state lies in -BOUND..BOUND
LENGTH = 2  # and every collection holds at most LENGTH items


class Gen:
    def __init__(self, rng: random.Random) -> None:
        self.rng = rng
        self.vars: dict[str, str] = {}
        self.locals: dict[str, str] = {}  # in the body being generated
        self.params: dict[str, str] = {}
        self.state = "s"  # how expressions name the state: "s" or "self"
        self.depth = 0
        self.returns = "None"  # what a body's return gives
        self.consts: dict[str, str] = {}  # the module's names bound to a value

    def pick(self, *xs):
        return self.rng.choice(xs)

    def chance(self, p: float) -> bool:
        return self.rng.random() < p

    def names(self, ty: str) -> list[str]:
        out = [f"{self.state}.{v}" for v, t in self.vars.items() if t == ty]
        out += [p for p, t in self.params.items() if t == ty]
        out += [n for n, t in self.locals.items() if t == ty]
        # a body that stores a module's list may change it: Python's aliasing
        out += [n for n, t in self.consts.items() if t == ty and (t in (INT, BOOL, TUPLE, FSET) or self.state == "s")]
        return out

    def size(self) -> str:
        """A range's bound, kept small: a big one would take Python all its memory."""
        return f"max(-4, min(4, {self.expr(INT)}))"

    def expr(self, ty: str) -> str:
        self.depth += 1
        try:
            names = self.names(ty)
            if self.depth > 3 or self.chance(0.3):
                if names and self.chance(0.6):
                    return self.pick(*names)
                return self.leaf(ty)
            return getattr(self, "e_" + {INT: "int", BOOL: "bool", TUPLE: "seq", LIST: "seq", FSET: "set", SET: "set", DICT: "dict"}[ty])(ty)
        finally:
            self.depth -= 1

    def leaf(self, ty: str) -> str:
        r = self.rng.randint
        if ty == INT:
            return str(r(-2, 3)) if self.chance(0.97) else self.pick("2147483647", "-2147483647", "2147483648", "10**9")
        if ty == BOOL:
            return self.pick("True", "False")
        n = r(0, 2)
        items = [str(r(-2, 3)) for _ in range(n)]
        if ty == TUPLE:
            return "()" if n == 0 else f"({', '.join(items)},)"
        if ty == LIST:
            return f"[{', '.join(items)}]"
        if ty in SETS:
            body = f"{{{', '.join(items)}}}" if items else ""
            return f"{'frozenset' if ty == FSET else 'set'}({body})"
        return "{" + ", ".join(f"{r(-1, 2)}: {x}" for x in items) + "}"

    def any_coll(self) -> tuple[str, str]:
        ty = self.pick(TUPLE, LIST, FSET, SET, DICT)
        return self.expr(ty), ty

    def e_int(self, _ty: str) -> str:
        e = self.expr
        k = self.rng.randint(0, 16)
        if k == 0:
            return f"({e(INT)} + {e(INT)})"
        if k == 1:
            return f"({e(INT)} - {e(INT)})"
        if k == 2:
            return f"({e(INT)} * {e(INT)})"
        if k == 3:
            return f"({e(INT)} // {e(INT)})"
        if k == 4:
            return f"({e(INT)} % {e(INT)})"
        if k == 5:
            return f"(-{e(INT)})"
        if k == 6:
            return f"len({self.any_coll()[0]})"
        if k == 7:
            return f"{self.pick('min', 'max')}({e(INT)}, {e(INT)})"
        if k == 8:
            return f"abs({e(INT)})"
        if k == 9:
            return f"sum({e(self.pick(TUPLE, FSET))})"
        if k == 10:
            return f"{e(self.pick(*SEQS))}[{e(INT)}]"
        if k == 11:
            return f"{e(DICT)}[{e(INT)}]"
        if k == 12:
            return f"{e(DICT)}.get({e(INT)}, {e(INT)})"
        if k == 13:
            return f"({e(INT)} if {e(BOOL)} else {e(INT)})"
        if k == 14:
            return f"{e(self.pick(*SEQS))}.count({e(INT)})"
        if k == 15:
            return f"{self.pick('min', 'max')}({e(self.pick(TUPLE, FSET))})"
        if k == 16 and self.chance(0.5):
            return self.pick(f"({e(INT)} ** {self.rng.randint(-1, 2)})", f"({e(BOOL)} + {e(INT)})", f"sum([{e(BOOL)}, {e(BOOL)}])",
                             f"(+{e(INT)})", f"sum(x {self.pick('*', '-')} {e(INT)} for x in {e(self.pick(*SEQS, FSET))})",
                             f"sum([x for x in {e(self.pick(*SEQS))} if x > {e(INT)}])")
        return f"{e(TUPLE)}.index({e(INT)})"

    def e_bool(self, _ty: str) -> str:
        e = self.expr
        k = self.rng.randint(0, 10)
        if k <= 1:
            op = self.pick("==", "!=", "<", "<=", ">", ">=")
            return f"({e(INT)} {op} {e(INT)})"
        if k == 2:
            ty = self.pick(*TYPES)
            other = ty if self.chance(0.8) else self.pick(*TYPES)  # Python: values of two types are unequal
            return f"({e(ty)} {self.pick('==', '!=')} {e(other)})"
        if k == 3:
            return f"({e(INT)} < {e(INT)} <= {e(INT)})"
        if k == 4:
            return f"({e(BOOL)} {self.pick('and', 'or')} {e(BOOL)})"
        if k == 5:
            return f"(not {e(BOOL)})"
        if k == 6:
            return f"({e(INT)} {self.pick('in', 'not in')} {self.any_coll()[0]})"
        if k == 7:
            return f"{self.pick('all', 'any')}(x > {e(INT)} for x in {e(self.pick(TUPLE, FSET))})"
        if k == 8:
            a, b = e(FSET), e(FSET)
            return self.pick(f"({a} <= {b})", f"({a} < {b})", f"{a}.isdisjoint({b})", f"{a}.issubset({b})")
        if k == 9:
            return f"({e(BOOL)} if {e(BOOL)} else {e(BOOL)})"
        if k == 10 and self.chance(0.6):
            ty = self.pick(TUPLE, LIST, FSET, SET, DICT)
            return self.pick(f"bool({e(ty)})", f"(not {e(ty)})", f"{self.pick('all', 'any')}([{e(BOOL)}, {e(BOOL)}])",
                             f"{self.pick('all', 'any')}({e(ty)})", f"{e(FSET)}.issuperset({e(FSET)})",
                             f"({e(INT)} in {e(DICT)}.{self.pick('keys', 'values')}())",
                             f"{self.pick('all', 'any')}(x {self.pick('<', '!=')} {e(INT)} for x in {e(ty)} if x {self.pick('>', '==')} {e(INT)})")
        return e(BOOL)

    def e_seq(self, ty: str) -> str:
        e = self.expr
        k = self.rng.randint(0, 11)
        wrap = (lambda x: f"tuple({x})") if ty == TUPLE else (lambda x: f"list({x})")
        if k == 10:
            items = ", ".join(self.pick(f"*{e(self.pick(*SEQS))}", e(INT)) for _ in range(self.rng.randint(1, 3)))
            return f"({items},)" if ty == TUPLE else f"[{items}]"
        if k == 11:
            comp = f"[x {self.pick('+', '%', '*')} {e(INT)} for x in {e(self.pick(*SEQS))}{self.pick('', f' if x != {e(INT)}')}]"
            return comp if ty == LIST else f"tuple({comp})"
        if k == 0:
            return f"({e(ty)} + {e(ty)})"
        if k == 1:
            return f"{e(ty)}[{e(INT)}:{e(INT)}]"
        if k == 2:
            return f"{e(ty)}[{self.pick('', e(INT))}:{self.pick('', e(INT))}]"
        if k == 3:
            return wrap(f"sorted({e(self.pick(FSET, TUPLE))})")
        if k == 4:
            return wrap(f"reversed({e(ty)})")
        if k == 5:
            return wrap(f"x {self.pick('+', '-', '*', '//', '%')} {e(INT)} for x in {e(self.pick(TUPLE, LIST))}")
        if k == 6:
            return wrap(f"range({self.size()}, {self.size()})")
        if k == 7:
            it = e(self.pick(FSET, DICT))
            return wrap(it if self.chance(0.1) else f"sorted({it})")  # iteration order: refused bare
        if k == 8:
            return wrap(f"x for x in {e(ty)} if x {self.pick('<', '>', '!=')} {e(INT)}")
        return wrap(f"range({self.size()}, {self.size()}, {self.size()})")

    def e_set(self, ty: str) -> str:
        e = self.expr
        k = self.rng.randint(0, 6)
        name = "frozenset" if ty == FSET else "set"
        if k <= 2:
            return f"({e(ty)} {self.pick('|', '&', '-', '^')} {e(ty)})"
        if k == 3:
            return f"{name}({e(self.pick(TUPLE, LIST))})"
        if k == 4:
            return f"{name}(x {self.pick('+', '%', '//')} {e(INT)} for x in {e(self.pick(TUPLE, FSET))})"
        if k == 5:
            return f"{e(ty)}.{self.pick('union', 'intersection', 'difference', 'symmetric_difference')}({e(ty)})"
        if k == 6 and self.chance(0.5):
            comp = self.pick(f"{{x {self.pick('+', '//', '%')} {e(INT)} for x in {e(self.pick(TUPLE, FSET, LIST))}{self.pick('', f' if x > {e(INT)}')}}}",
                             f"{{*{e(self.pick(TUPLE, FSET))}, {e(INT)}}}")
            return comp if ty == SET else f"frozenset({comp})"
        return f"{name}({e(DICT)}.{self.pick('keys', 'values')}())"

    def e_dict(self, _ty: str) -> str:
        e = self.expr
        k = self.rng.randint(0, 5)
        if k == 4:
            return f"({e(DICT)} | {e(DICT)})"
        if k == 5:
            return self.pick("dict()", f"{{x: x {self.pick('+', '*')} {e(INT)} for x in {e(self.pick(TUPLE, FSET))} if x != {e(INT)}}}")
        if k == 0:
            return f"{{x: {e(INT)} for x in {e(self.pick(TUPLE, FSET))}}}"
        if k == 1:
            return f"{{{e(INT)}: {e(INT)}}}"
        if k == 2:
            return f"dict({e(DICT)})"
        return f"{{x: x {self.pick('+', '*', '%')} {e(INT)} for x in range({self.size()}, {self.size()})}}"

    # -- statements -----------------------------------------------------------

    def body(self, indent: str, n: int, loop: bool = False) -> list[str]:
        out = []
        for _ in range(n):
            out += self.stmt(indent, loop)
        return out or [indent + "pass"]

    def stmt(self, ind: str, loop: bool) -> list[str]:
        k = self.rng.randint(0, 16)
        vars_ = list(self.vars)
        if k <= 2 and vars_:
            v = self.pick(*vars_)
            return [f"{ind}self.{v} = {self.expr(self.vars[v])}"]
        if k == 3:
            ints = [v for v, t in self.vars.items() if t == INT]
            if ints:
                return [f"{ind}self.{self.pick(*ints)} {self.pick('+=', '-=', '*=', '//=', '%=')} {self.expr(INT)}"]
        if k == 4:
            ty = self.pick(INT, INT, BOOL, TUPLE, LIST, FSET, DICT)
            name = self.pick("a", "b", "c")
            if name in self.locals and self.locals[name] != ty:
                name += "_" + str(len(self.locals))
            line = f"{ind}{name}{f': {ty}' if self.chance(0.2) else ''} = {self.expr(ty)}"
            self.locals[name] = ty
            return [line]
        if k == 5:
            test = self.expr(BOOL) if self.chance(0.8) else self.expr(self.pick(TUPLE, LIST, FSET, SET, DICT))
            out = [f"{ind}if {test}:"] + self.body(ind + "    ", self.rng.randint(1, 2), loop)
            if self.chance(0.3):
                out += [f"{ind}elif {self.expr(BOOL)}:"] + self.body(ind + "    ", 1, loop)
            if self.chance(0.5):
                out += [f"{ind}else:"] + self.body(ind + "    ", 1, loop)
            return out
        if k == 6 and self.depth == 0:
            unordered = self.expr(self.pick(FSET, DICT))
            it = self.pick(f"range({self.size()}, {self.size()})", self.expr(self.pick(TUPLE, LIST)),
                           unordered if self.chance(0.1) else f"sorted({unordered})")
            var = self.pick("i", "j")
            had = self.locals.get(var)
            self.locals[var] = INT
            self.depth += 1
            out = [f"{ind}for {var} in {it}:"] + self.body(ind + "    ", self.rng.randint(1, 2), True)
            self.depth -= 1
            if had is not None and had != INT:
                self.locals[var] = had
            return out
        if k == 7 and self.depth == 0:
            # a while bounded by a counter that only rises
            name = f"w{len(self.locals)}"
            self.locals[name] = INT
            self.depth += 1
            inner = self.body(ind + "    ", 1, True)
            self.depth -= 1
            return [f"{ind}{name} = 0", f"{ind}while {name} < {self.rng.randint(0, 3)}:", f"{ind}    {name} += 1"] + inner
        if k == 8:
            colls = [v for v, t in self.vars.items() if t in (LIST, SET, DICT)]
            if colls:
                v = self.pick(*colls)
                t = self.vars[v]
                if t == LIST:
                    return [f"{ind}self.{v}.{self.pick('append', 'append', 'pop', 'extend', 'clear')}"
                            f"({self.expr(INT) if self.chance(0.5) else ''})".replace(".extend()", ".extend([])")
                            .replace(".append()", ".append(0)").replace(f".pop({self.expr(INT)})", ".pop()")]
                if t == SET:
                    return [self.pick(f"{ind}self.{v}.{self.pick('add', 'discard', 'remove')}({self.expr(INT)})",
                                      f"{ind}self.{v}.update({self.expr(self.pick(SET, FSET, TUPLE))})", f"{ind}self.{v}.clear()")]
                return self.pick([f"{ind}self.{v}[{self.expr(INT)}] = {self.expr(INT)}"], [f"{ind}del self.{v}[{self.expr(INT)}]"],
                                 [f"{ind}self.{v}.pop({self.expr(INT)})"], [f"{ind}self.{v}.update({self.expr(DICT)})"],
                                 [f"{ind}self.{v}.clear()"])
        if k == 9:
            seqs = [v for v, t in self.vars.items() if t == LIST]
            if seqs:
                return [f"{ind}self.{self.pick(*seqs)}[{self.expr(INT)}] = {self.expr(INT)}"]
        if k == 10 and self.chance(0.5):
            return [f"{ind}assert {self.expr(BOOL)}"]
        if k == 11 and self.chance(0.4):
            return [f"{ind}if {self.expr(BOOL)}:", f"{ind}    raise ValueError('no')"]
        if k == 12 and loop:
            return [f"{ind}if {self.expr(BOOL)}:", f"{ind}    {self.pick('break', 'continue')}"]
        if k == 14:
            colls = [v for v, t in self.vars.items() if t in (LIST, SET, DICT)]
            if colls:
                v = self.pick(*colls)
                name = f"al{len(self.locals)}"
                mutate = {LIST: f"{name}.append({self.expr(INT)})", SET: f"{name}.add({self.expr(INT)})",
                          DICT: f"{name}[{self.expr(INT)}] = {self.expr(INT)}"}[self.vars[v]]
                self.locals[name] = self.vars[v]
                copy = self.pick(f"self.{v}", f"{ {LIST: 'list', SET: 'set', DICT: 'dict'}[self.vars[v]] }(self.{v})".replace(" ", ""))
                return [f"{ind}{name} = {copy}", f"{ind}{mutate}"]
        if k == 15:
            a, b = f"u{len(self.locals)}", f"u{len(self.locals) + 1}"
            value = self.expr(TUPLE)
            self.locals[a] = self.locals[b] = INT
            return [f"{ind}{a}, {b} = {value}"]
        if k == 16 and self.chance(0.05) and self.depth == 0:
            return [f"{ind}while True:", f"{ind}    pass"]
        if k == 13 and self.chance(0.3):
            # well typed: an action returns None, a contract its int
            value = f" {self.expr(INT)}" if self.returns == INT else ""
            return [f"{ind}if {self.expr(BOOL)}:", f"{ind}    return{value}"]
        return [f"{ind}pass"]


def constant(g: Gen, ty: str, depth: int = 0) -> str:
    """A value the module binds, in what a model computes without running
    it: displays (a key given twice, True among 1s), range, set, tuple and
    the module's other names."""
    r, pick = g.rng.randint, g.pick
    names = [n for n, t in g.consts.items() if t == ty]
    if names and g.chance(0.2):
        return pick(*names)
    if ty == INT:
        k = r(0, 9)
        if k == 0 and depth < 2:
            return f"-{constant(g, INT, depth + 1)}"
        return pick(f"{r(0, 3)} - {r(0, 3)}", "2147483647", "2**31") if k == 1 else str(r(-3, 3))
    if ty == BOOL:
        return pick("True", "False")
    if depth > 1:
        return g.leaf(ty)
    items = [constant(g, INT, depth + 1) if g.chance(0.9) else pick("True", "False") for _ in range(r(0, 3))]
    if ty in SEQS:
        k = r(0, 2)
        if k == 0:
            body = ", ".join(items)
            return f"[{body}]" if ty == LIST else f"({body}{',' if items else ''})"
        if k == 1:
            return f"{'list' if ty == LIST else 'tuple'}(range({', '.join(str(r(-3, 3)) for _ in range(r(1, 2)))}{pick('', ', 2', ', -1', ', -2')}))"
        return f"{'list' if ty == LIST else 'tuple'}({constant(g, pick(*SEQS, FSET), depth + 1)})"
    if ty in SETS:
        name = "frozenset" if ty == FSET else "set"
        return pick(f"{name}({{{', '.join(items)}}})" if items else f"{name}()", f"{name}(range({r(-2, 2)}, {r(-2, 3)}))",
                    f"{name}({constant(g, pick(*SEQS), depth + 1)})", f"{{{', '.join(items)}}}" if items and ty == SET else f"{name}()")
    keys = items + ([pick(*items)] if items and g.chance(0.3) else [])  # a key twice: Python keeps the last value
    return "{" + ", ".join(f"{k}: {constant(g, INT, depth + 1)}" for k in keys) + "}"


def constants(g: Gen) -> list[str]:
    """The module's names, each bound to a constant, perhaps again."""
    lines = []
    for i in range(g.rng.choice((0, 0, 1, 2, 3))):
        name, ty = f"K{i}", g.rng.choice((INT, INT, BOOL, TUPLE, LIST, FSET, SET, DICT))
        value = constant(g, ty)
        lines.append(f"{name}{f': {ty}' if g.chance(0.15) else ''} = {value}")
        if g.chance(0.15):  # bound again: Python reads the last
            lines.append(g.pick(f"{name} = {constant(g, ty)}", *[f"{name} += {constant(g, INT)}"] * (ty == INT),
                                f"{name}, _K{i} = {constant(g, ty)}, 0"))
        g.consts[name] = ty
    return lines + [""] * bool(lines)


def bounded(g: Gen, v: str, ty: str) -> str:
    x = f"s.{v}"
    if ty == INT:
        return f"-{BOUND} <= {x} <= {BOUND}"
    if ty == BOOL:
        return "True"
    if ty == DICT:
        return f"len({x}) <= {LENGTH} and all(-{BOUND} <= k <= {BOUND} and -{BOUND} <= {x}[k] <= {BOUND} for k in {x})"
    return f"len({x}) <= {LENGTH} and all(-{BOUND} <= k <= {BOUND} for k in {x})"


def spec(rng: random.Random) -> str:
    g = Gen(rng)
    top = constants(g)
    if rng.random() < 0.15:
        return contract(g, top)
    for i in range(rng.randint(1, 3)):
        name = rng.choice(NAMES) if rng.random() < 0.1 else f"v{i}"
        if name in g.vars:
            name = f"v{i}"
        g.vars[name] = rng.choice(TYPES)
    # a dataclass takes no mutable default, and no default before one without:
    # mutable variables come first, and take their value from Init
    g.vars = dict(sorted(g.vars.items(), key=lambda kv: kv[1] not in (LIST, SET, DICT)))
    # most specifications count their steps in tick, and their random parts
    # hold only after `delay` of them: else nearly all fail in the first state
    delay = rng.choice((0, 1, 2, 3, 3))

    def later(e: str) -> str:
        return f"s.tick <= {delay} or {e}" if delay else e

    lines = []
    clauses = []
    g.state = "s"
    mutable = [v for v, t in g.vars.items() if t in (LIST, SET, DICT)]
    if mutable:
        clauses.append(f"    init=Init(lambda s: {' and '.join(f's.{v} == {g.leaf(g.vars[v])}' for v in mutable)}),")
    for i in range(rng.randint(0, 2)):
        clauses.append(f"    inv{i}=Invariant(lambda s: {later(g.expr(BOOL))}),")
    if rng.random() < 0.15:
        v = rng.choice(list(g.vars))
        clauses.append(f"    step=ActionInvariant(lambda s: {later(f'prime(s.{v}) {rng.choice(['==', '!='])} {g.expr(g.vars[v])}')}),")
    lines.append("@spec(" + ("\n" + "\n".join(clauses) + "\n" if clauses else "") + ")")
    lines.append("@dataclass")
    lines.append("class S:")
    for v, ty in g.vars.items():
        g.state = "s"
        lines.append(f"    {v}: State[{ty}]" + ("" if v in mutable else f" = {g.leaf(ty)}"))
    if delay:
        lines.append("    tick: State[int] = 0")
    actions = []
    for a in range(rng.randint(1, 3)):
        name = f"act{a}"
        actions.append(name)
        g.params = {f"p{i}": INT for i in range(rng.randint(0, 2))}
        g.locals = {}
        params = "".join(f", {p}: int" for p in g.params)
        pnames = "".join(f", {p}" for p in g.params)
        g.state = "s"
        clauses = []
        if rng.random() < 0.3:
            clauses.append(f"Requires(lambda s{pnames}: {later(g.expr(BOOL))})")
        pred = None
        if rng.random() < 0.3:
            v = rng.choice(list(g.vars))
            pred = (f"prime(s.{v}) == {g.expr(g.vars[v])}" if rng.random() < 0.7 else
                    f"implies({g.expr(BOOL)}, unchanged({', '.join(f's.{x}' for x in rng.sample(list(g.vars), rng.randint(1, len(g.vars))))}))"
                    if rng.random() < 0.4 else g.expr(BOOL))
        clauses.append(f"Action(lambda s{pnames}: {later(pred)})" if pred else "Action()")
        if rng.random() < 0.15:
            clauses.append(f"Ensures(lambda s{pnames}, result: {later(g.expr(BOOL))})")
        if rng.random() < 0.15:
            frame = rng.sample(list(g.vars), rng.randint(1, len(g.vars))) + ["tick"] * bool(delay)
            clauses.append(f"Modifies({', '.join(repr(f) for f in frame)})")
        g.state = "self"
        if delay:  # tick last: a raise after a write to state is refused
            body = ([f"        if self.tick > {delay}:"] + g.body("            ", rng.randint(1, 4))
                    + ["        self.tick += 1"])
        else:
            body = g.body("        ", rng.randint(1, 4))
        lines.append("")
        lines.append(f"    def {name}(self{params}) -> Annotated[None, {', '.join(clauses)}]:")
        lines += body
    g.state = "s"
    g.params = {}
    g.locals = {}
    constraint = " and ".join([f"({bounded(g, v, t)})" for v, t in g.vars.items()] + [f"s.tick <= {delay + 2}"] * bool(delay))
    deadlock = rng.choice(["False", "True"])
    if rng.random() < 0.15:
        v = rng.choice(list(g.vars))
        deadlock += f", action_constraint=lambda s: {later(f'prime(s.{v}) != {g.expr(g.vars[v])}')}"
    lines.append("")
    lines.append("")
    lines.append(
        f"model = Model(S, domains={{int: range({rng.randint(-2, 0)}, {rng.randint(1, 3)})}}, "
        f"state_constraint=lambda s: {constraint}, check_deadlock={deadlock})"
    )
    return HEADER + "\n".join(top + lines) + "\n"


def contract(g: Gen, top: list[str]) -> str:
    g.params = {f"p{i}": INT for i in range(g.rng.randint(1, 2))}
    g.returns = INT
    g.state = "self"
    g.vars = {}
    ens = g.expr(BOOL)  # before the body: its locals are no names here
    body = g.body("    ", g.rng.randint(1, 3))
    body.append(f"    return {g.expr(INT)}")
    names = ", ".join(g.params)
    return HEADER + "\n".join([
        *top,
        f"def f({', '.join(f'{p}: int' for p in g.params)}) -> Annotated[int, Ensures(lambda {names}, result: {ens} or result >= 0)]:",
        *body,
        "",
        "",
        f"model = Model(f, domains={{int: range({g.rng.randint(-3, 0)}, {g.rng.randint(1, 3)})}})",
    ]) + "\n"


HEADER = '''from dataclasses import dataclass
from typing import Annotated

from temporal_typing import (Action, ActionInvariant, Ensures, Init, Invariant, Model, Modifies, Requires, State, implies, prime, spec,
                             unchanged)


'''

if __name__ == "__main__":
    print(spec(random.Random(int(sys.argv[1]) if len(sys.argv) > 1 else 0)))

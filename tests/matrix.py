"""Every operation tanny translates, on every type a state holds.

    python3 tests/matrix.py             # count the cases
    python3 tests/matrix.py NAME        # print one

Random specifications reach a pair of types when the weights say so; the
ones Python and TLA⁺ part on (a bool where an int is, a str ordered, a
tuple in a set) they reached by luck, and some never. Here each operation
is applied to each type, and each binary one to each pair of types that
may meet: the same type, a bool and an int, an item and its collection.
A case is a specification whose state takes each type's values in turn;
its invariant applies the operation, and its action computes it in a body.
`fuzz.py matrix` judges each as `diff` does: tanny and Python agree, or
tanny refuses.
"""

from __future__ import annotations

import re
import sys
from collections.abc import Iterator

# a type, its values: the first is the initial one; an empty collection,
# a negative, a bool among ints, where each part
TYPES: dict[str, tuple[str, ...]] = {
    "int": ("0", "-3", "2"),
    "bool": ("False", "True"),
    "str": ("''", "'b'", "'a'"),
    "None": ("None",),
    "int | None": ("None", "1"),
    "int | bool": ("True", "0", "2"),
    "tuple[int, ...]": ("()", "(2, -1, 2)"),
    "tuple[bool, ...]": ("()", "(True, False)"),
    "tuple[str, ...]": ("()", "('b', 'a')"),
    "tuple[int, int]": ("(0, 1)", "(-1, 0)"),
    "list[int]": ("[]", "[3, 1]"),
    "list[bool]": ("[]", "[True, True]"),
    "frozenset[int]": ("frozenset()", "frozenset({1, -2})"),
    "frozenset[bool]": ("frozenset()", "frozenset({True, False})"),
    "frozenset[str]": ("frozenset()", "frozenset({'b', 'a'})"),
    "frozenset[tuple[int, int]]": ("frozenset()", "frozenset({(1, 0), (0, 1)})"),
    "dict[int, int]": ("{}", "{1: 0, -1: 2}"),
    "dict[bool, int]": ("{}", "{True: 1, False: 0}"),
    "dict[str, int]": ("{}", "{'b': 1, 'a': 0}"),
}

UNARY = (
    "len(a)", "sorted(a)", "min(a)", "max(a)", "sum(a)", "any(a)", "all(a)", "not a", "-a", "abs(a)",
    "list(a)", "tuple(a)", "frozenset(a)", "set(a)", "list(reversed(a))", "a[0]", "a[-1]", "a[1:]", "a[:-1]",
    "[x for x in a]", "{x for x in a}", "{x: 0 for x in a}", "list(enumerate(a))", "list(zip(a, a))",
    "a.keys()", "a.values()", "sorted(a.items())", "a.copy()", "(a, a)", "[a]", "{a}", "{a: 1}",
    "a if a else a", "a and a", "a or a", "a + a", "a * 2", "a - a", "a // 2", "a % 2", "a ** 2",
    "a | a", "a & a", "a ^ a", "a == a", "a < a", "a <= a", "a is None", "a is not None",
    "sum(x for x in a)", "max(x for x in a)", "min(a, a)", "max(a, a)", "range(a)", "list(range(a))",
)

BINARY = (
    "a == b", "a != b", "a < b", "a <= b", "a in b", "a not in b", "a + b", "a - b", "a * b", "a // b",
    "a % b", "a | b", "a & b", "a ^ b", "b.count(a)", "b.index(a)", "b.get(a)", "b.get(a, 0)", "b[a]",
    "min(a, b)", "max(a, b)", "a and b", "a or b", "a if b else a", "[a, b]", "{a, b}", "{a: b}", "(a, b)",
    "b.union(a)", "b.issubset(a)", "b.isdisjoint(a)", "b.difference(a)", "a in b.keys()", "a in b.values()",
    "sorted([a, b])", "sum([a, b])", "{**b, a: 0}", "[*b, a]", "{*b, a}", "b + [a]", "b + (a,)",
)

# what a body does to its state: `self.a`, then a statement that changes it
MUTATIONS = (
    "self.a.append(self.b)", "self.a.add(self.b)", "self.a.remove(self.b)", "self.a.discard(self.b)",
    "self.a[self.b] = 0", "del self.a[self.b]", "self.a.pop(self.b)", "self.a.update(self.b)",
    "self.a.extend(self.b)", "self.a += self.b", "self.a -= self.b", "self.a |= self.b", "self.a.sort()",
    "self.a.reverse()", "self.a.clear()", "self.a.pop()", "self.a.insert(0, self.b)",
)


def pairs() -> Iterator[tuple[str, str]]:
    """The pairs of types an operation may meet: each with itself, a bool
    with an int, None with each, and an item with each collection."""
    names = list(TYPES)
    for t in names:
        yield t, t
    for a, b in (("int", "bool"), ("bool", "int"), ("int | bool", "int"), ("int", "int | bool"), ("int", "str"),
                 ("int", "int | None"), ("int | None", "int"), ("tuple[int, int]", "tuple[int, ...]")):
        yield a, b
    for item in ("int", "bool", "str", "tuple[int, int]", "None"):
        for coll in names:
            if "[" in coll and coll != item:
                yield item, coll
    for coll in names:
        if "[" in coll:
            yield coll, "int"


def cycle(name: str, values: tuple[str, ...]) -> str:
    """`self.name` set to the value after its own, the last to the first."""
    out = values[0]
    for here, after in zip(reversed(values[:-1]), reversed(values[1:])):
        out = f"{after} if self.{name} == {here} else ({out})"
    return out


def declare(name: str, t: str) -> str:
    """A field of type `t` holding its first value."""
    default = TYPES[t][0]
    if t.startswith(("list", "dict")):  # a dataclass's mutable default
        default = f"field(default_factory=lambda: {default})"
    return f"    {name}: State[{t}] = {default}"


def case(op: str, ta: str, tb: str | None) -> str:
    fields = [("a", ta)] + ([("b", tb)] if tb else [])
    decl, steps = [], []
    for name, t in fields:
        decl.append(declare(name, t))
        if len(TYPES[t]) > 1:
            steps.append(f"        self.{name} = {cycle(name, TYPES[t])}")
    pred, body = _on(op, "s."), _on(op, "self.")
    return f'''from dataclasses import dataclass, field
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(holds=Invariant(lambda s: ({pred}) == ({pred})))
@dataclass
class Case:
{chr(10).join(decl)}
    r: State[bool] = True

    def step(self) -> Annotated[None, Action()]:
{chr(10).join(steps) or "        pass"}

    def compute(self) -> Annotated[None, Action()]:
        self.r = ({body}) == ({body})


model = Model(Case, check_deadlock=False)
'''


def mutation(stmt: str, ta: str, tb: str) -> str:
    """A body that changes `self.a` with `self.b`, keeps what it made in
    `self.out` and puts `self.a` back: a finite state."""
    src = case("a", ta, tb)
    first = TYPES[ta][0]
    return src.replace("    r: State[bool] = True", f"    r: State[bool] = True\n{declare('out', ta)}").replace(
        "        self.r = (self.a) == (self.a)", f"        {stmt}\n        self.out = self.a\n        self.a = {first}"
    )


def _on(op: str, state: str) -> str:
    """`op` with its operands, `a` and `b`, as fields of `state`."""
    return re.sub(r"\b([ab])\b(?!\()", lambda m: state + m.group(1), op)


def cases() -> Iterator[tuple[str, str]]:
    """Each case, by a name that says what it is."""
    for t in TYPES:
        for op in UNARY:
            yield f"{op} | a: {t}", case(op, t, None)
    for ta, tb in pairs():
        for op in BINARY:
            yield f"{op} | a: {ta}, b: {tb}", case(op, ta, tb)
        if ta.startswith(("list", "dict", "frozenset")) or tb == "int":
            for stmt in MUTATIONS:
                yield f"{stmt} | a: {ta}, b: {tb}", mutation(stmt, ta, tb)


if __name__ == "__main__":
    all_cases = dict(cases())
    if len(sys.argv) > 1:
        print(all_cases[sys.argv[1]])
    else:
        print(len(all_cases), "cases")

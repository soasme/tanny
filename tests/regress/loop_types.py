"""A local a loop's body assigns a value of another type than it held on
entry: its test, and its body's reads before the assignment, were
translated with the type on entry, so Manyan applied ~ to an integer and
Tanny gave ERROR internal. A loop's locals now take every type its turns
give them, and the truth of a local of a bool or an int is refused. Found
by make fuzz, a mutant of changed = True to changed = 1.

Expected:
    while_test: ERROR unsupported
    read_in_body: ERROR unsupported
    for_body: ERROR unsupported
    grown: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Invariant, Model, Pure, State, spec


def reachable(adj: dict[int, frozenset[int]], start: int) -> Pure[frozenset[int]]:
    seen = {start}
    changed = True
    while changed:
        changed = False
        for n in sorted(seen):
            for m in sorted(adj.get(n, frozenset())):
                if m not in seen:
                    seen.add(m)
                    changed = 1
    return frozenset(seen)


@spec(init=Init(lambda s: s.adj == {}), ok=Invariant(lambda s: 0 in reachable(s.adj, 0)))
@dataclass
class WhileTest:
    adj: State[dict[int, frozenset[int]]]

    def link(self, a: int, b: int) -> Annotated[None, Action()]:
        self.adj = {**self.adj, a: self.adj.get(a, frozenset()) | {b}}


def steps(n: int) -> Pure[int]:
    k = 0
    more = True
    while k < n:
        if more:
            k += 1
        more = k
    return k


@spec(ok=Invariant(lambda s: steps(s.n) == s.n))
@dataclass
class ReadInBody:
    n: State[int] = 0

    def up(self) -> Annotated[None, Action()]:
        if self.n < 2:
            self.n += 1


@spec(ok=Invariant(lambda s: s.n < 3))
@dataclass
class ForBody:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        flag = False
        for i in range(2):
            if not flag:
                self.n = i
            flag = i


def total(xs: tuple[int, ...]) -> Pure[int]:
    best = None
    seen = []
    for x in xs:
        if best is None:
            best = x
        seen.append(x)
    return len(seen) + (0 if best is None else best)


@spec(ok=Invariant(lambda s: total(s.xs) < 9))
@dataclass
class Grown:
    xs: State[tuple[int, ...]] = ()

    def push(self, x: int) -> Annotated[None, Action()]:
        if len(self.xs) < 2:
            self.xs = (*self.xs, x)


while_test = Model(WhileTest, domains={int: range(0, 2)}, check_deadlock=False)
read_in_body = Model(ReadInBody, check_deadlock=False)
for_body = Model(ForBody, check_deadlock=False)
grown = Model(Grown, domains={int: range(0, 2)}, check_deadlock=False)

"""Bools where integers are, past a comparison tanny writes: Python holds
True == 1 and counts True as 1; TLA⁺ does neither.

Expected:
    counted: PASS
    keyed: ERROR unsupported
    joined: ERROR unsupported
    added: ERROR unsupported
    wide: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Invariant, Model, State, spec

FLAGS = {False: 0, True: 1}
TRUTHS = (0, False, -2)
WIDE = {-1: 1, 2**31: 0}  # 2**31 - 1 is TLA+'s last integer


@spec(counted=Invariant(lambda s: sum(FLAGS) == 1 and sum(frozenset(FLAGS.keys())) == 1 and sum({True}) == 1))
@dataclass
class Counted:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(keyed=Invariant(lambda s: TRUTHS.count(s.n) == 2))
@dataclass
class Keyed:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(joined=Invariant(lambda s: frozenset({1}).symmetric_difference(s.flags) == frozenset()))
@dataclass
class Joined:
    flags: State[frozenset[bool]] = frozenset({True})

    def go(self) -> Annotated[None, Action()]:
        self.flags = frozenset({True})


@spec(init=Init(lambda s: s.seen == {1: 0}))
@dataclass
class Added:
    seen: State[dict[int, int]]

    def go(self) -> Annotated[None, Action()]:
        self.seen[True] = 1


@spec(wide=Invariant(lambda s: sum(WIDE) > 0))
@dataclass
class Wide:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


counted = Model(Counted, check_deadlock=False)
keyed = Model(Keyed, check_deadlock=False)
joined = Model(Joined, check_deadlock=False)
added = Model(Added, check_deadlock=False)
wide = Model(Wide, check_deadlock=False)

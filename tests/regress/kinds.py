"""Each operation on values of a kind Python takes there, found by
tests/matrix.py: what it does not take Python raises on, and tanny refused
it or gave a PASS. A dict's values may repeat, and None is no number.

Expected:
    unhashed: ERROR unsupported
    spread: ERROR unsupported
    frozen: ERROR unsupported
    copied: ERROR unsupported
    viewed: ERROR unsupported
    repeated: PASS
    nothing: FAIL runtime
    flags: PASS
    widened: PASS
"""

from dataclasses import dataclass, field
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(member=Invariant(lambda s: s.xs in {(1,), (2,)} or {s.xs: 1} != {}))  # a list is no key
@dataclass
class Unhashed:
    xs: State[list[int]] = field(default_factory=lambda: [1])

    def go(self) -> Annotated[None, Action()]:
        self.xs = [2]


@spec(merged=Invariant(lambda s: {**s.t, 0: 0} != {}))  # ** of a tuple
@dataclass
class Spread:
    t: State[tuple[int, ...]] = ()

    def go(self) -> Annotated[None, Action()]:
        self.t = (1,)


@spec()
@dataclass
class Frozen:
    s: State[frozenset[int]] = frozenset()

    def go(self) -> Annotated[None, Action()]:
        self.s.add(1)  # a frozenset has no add


@spec(same=Invariant(lambda s: s.t.copy() == s.t))  # a tuple has no copy
@dataclass
class Copied:
    t: State[tuple[int, ...]] = ()

    def go(self) -> Annotated[None, Action()]:
        self.t = (1,)


@spec(viewed=Invariant(lambda s: s.d.values() == s.d.values()))  # equal only to itself
@dataclass
class Viewed:
    d: State[dict[int, int]] = field(default_factory=lambda: {1: 1})

    def go(self) -> Annotated[None, Action()]:
        self.d = {1: 1}


@spec(two=Invariant(lambda s: sum(s.d.values()) == 2 and len(s.d.values()) == 2 and sorted(s.d.values()) == [1, 1]))
@dataclass
class Repeated:
    d: State[dict[int, int]] = field(default_factory=lambda: {1: 1, 2: 1})

    def go(self) -> Annotated[None, Action()]:
        self.d = {2: 1, 1: 1}


@spec(negated=Invariant(lambda s: -s.n <= 1))  # -None raises
@dataclass
class Nothing:
    n: State[int | None] = 1

    def go(self) -> Annotated[None, Action()]:
        self.n = None


@spec(ordered=Invariant(lambda s: (s.b < True) == (not s.b) and s.b <= True))  # False < True
@dataclass
class Flags:
    b: State[bool] = False

    def go(self) -> Annotated[None, Action()]:
        self.b = not self.b


# union's members are the receiver's and its argument's: ints, not none
@spec(some=Invariant(lambda s: any(frozenset().union(s.xs)) == (s.xs != frozenset({0}))))
@dataclass
class Widened:
    xs: State[frozenset[int]] = frozenset({0})

    def go(self) -> Annotated[None, Action()]:
        self.xs = frozenset({0, -1}) if self.xs == frozenset({0}) else frozenset({0})


unhashed = Model(Unhashed)
spread = Model(Spread)
frozen = Model(Frozen)
copied = Model(Copied)
viewed = Model(Viewed)
repeated = Model(Repeated)
nothing = Model(Nothing)
flags = Model(Flags)
widened = Model(Widened)

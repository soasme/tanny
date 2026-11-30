"""A body's locals, read in order (checker.md §4.3).

Expected:
    unassigned: ERROR unknown-name
    one_path: FAIL runtime go
    other_path: FAIL runtime go
    unpacked: FAIL runtime go
    aliased: ERROR unsupported
    copied: PASS
"""

from dataclasses import dataclass, field
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(small=Invariant(lambda s: s.n < 5))
@dataclass
class Unassigned:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        a, b = (a, 1)  # a is read before any assignment to it: the front-end says so
        self.n = b


@spec(small=Invariant(lambda s: s.n < 5))
@dataclass
class OnePath:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        if self.n > 0:
            x = 1
        self.n = x  # assigned on one path only: Python's UnboundLocalError at n == 0


@spec(small=Invariant(lambda s: s.n < 5))
@dataclass
class OtherPath:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        if self.n > 0:
            x = 1
        else:
            self.n = x  # the branch above assigns it: a known name, unbound here


@spec(small=Invariant(lambda s: s.n < 5))
@dataclass
class Unpacked:
    xs: State[tuple[int, ...]] = (1, 2, 3)
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        a, b = self.xs  # three values into two names: ValueError
        self.n = a + b


@spec(empty=Invariant(lambda s: s.items == []))
@dataclass
class Aliased:
    items: State[list[int]] = field(default_factory=list)

    def go(self) -> Annotated[None, Action()]:
        xs = self.items
        xs.append(1)  # changes self.items too, in Python


@spec(empty=Invariant(lambda s: s.items == []))
@dataclass
class Copied:
    items: State[list[int]] = field(default_factory=list)
    flag: State[bool] = False

    def go(self) -> Annotated[None, Action()]:
        xs = list(self.items)
        xs.append(1)  # a copy: the state stays as it was
        self.flag = not self.flag


unassigned = Model(Unassigned, check_deadlock=False)
one_path = Model(OnePath, check_deadlock=False)
other_path = Model(OtherPath, check_deadlock=False)
unpacked = Model(Unpacked, check_deadlock=False)
aliased = Model(Aliased, check_deadlock=False)
copied = Model(Copied, check_deadlock=False)

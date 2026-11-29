"""Python evaluates every operand and argument; a TLA+ operator only what it
reads. Each failure here, after go, is in a value tanny's translation once
never read.

Expected:
    default_argument: FAIL runtime go
    empty_membership: FAIL runtime go
    unequal_types: FAIL runtime go
    pure_argument: FAIL runtime go
    power_of_zero: FAIL runtime go
    empty_times: FAIL runtime go
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Invariant, Model, Pure, State, spec


@spec(init=Init(lambda s: s.d == {0: 0}), ok=Invariant(lambda s: s.d.get(0, 1 // s.zero) == 0))
@dataclass
class DefaultArgument:
    d: State[dict[int, int]]
    zero: State[int] = 1

    def go(self) -> Annotated[None, Action()]:
        self.zero = 0


@spec(ok=Invariant(lambda s: (1 // s.zero) not in ()))
@dataclass
class EmptyMembership:
    zero: State[int] = 1

    def go(self) -> Annotated[None, Action()]:
        self.zero = 0


# an int is never a frozenset, yet Python builds the frozenset first
@spec(ok=Invariant(lambda s: s.zero != frozenset({1 // s.zero})))
@dataclass
class UnequalTypes:
    zero: State[int] = 1

    def go(self) -> Annotated[None, Action()]:
        self.zero = 0


@spec(ok=Invariant(lambda s: s.first(1 // s.zero) == 1))
@dataclass
class PureArgument:
    zero: State[int] = 1

    def first(self, x: int) -> Pure[int]:
        return 1

    def go(self) -> Annotated[None, Action()]:
        self.zero = 0


@spec(ok=Invariant(lambda s: (1 // s.zero) ** 0 == 1))
@dataclass
class PowerOfZero:
    zero: State[int] = 1

    def go(self) -> Annotated[None, Action()]:
        self.zero = 0


@spec(ok=Invariant(lambda s: [] * (1 // s.zero) == []))
@dataclass
class EmptyTimes:
    zero: State[int] = 1

    def go(self) -> Annotated[None, Action()]:
        self.zero = 0


default_argument = Model(DefaultArgument, check_deadlock=False)
empty_membership = Model(EmptyMembership, check_deadlock=False)
unequal_types = Model(UnequalTypes, check_deadlock=False)
pure_argument = Model(PureArgument, check_deadlock=False)
power_of_zero = Model(PowerOfZero, check_deadlock=False)
empty_times = Model(EmptyTimes, check_deadlock=False)

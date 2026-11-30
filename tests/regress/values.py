"""Values as Python compares and computes them.

Expected:
    list_is_no_tuple: PASS
    bool_arithmetic: PASS
    powers: PASS
    negative_power: ERROR unsupported
    nested: PASS
    constant_invariant: PASS
    defaulted: PASS
    overflowed: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Invariant, Model, State, spec


@spec(init=Init(lambda s: s.xs == [1]), differ=Invariant(lambda s: s.xs != (1,) and s.xs == [1]))
@dataclass
class ListIsNoTuple:
    xs: State[list[int]]

    def go(self) -> Annotated[None, Action()]:
        self.xs = [1]


@spec(counts=Invariant(lambda s: s.n == sum([s.flag, s.flag, True]) - (s.flag + s.flag)))
@dataclass
class BoolArithmetic:
    n: State[int] = 1
    flag: State[bool] = False

    def go(self) -> Annotated[None, Action()]:
        self.flag = not self.flag


@spec(one=Invariant(lambda s: s.n ** 0 == 1 and 0 ** 0 == 1 and s.n ** 2 >= 0))
@dataclass
class Powers:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = (self.n + 1) % 3


@spec(half=Invariant(lambda s: s.n ** -1 <= 1))  # a float: no declared type holds it
@dataclass
class NegativePower:
    n: State[int] = 1

    def go(self) -> Annotated[None, Action()]:
        pass


# x is bound in both comprehensions: TLA+ forbids that shadowing
@spec(pairs=Invariant(lambda s: all(any(x == x for x in s.xs) for x in s.xs)))
@dataclass
class Nested:
    xs: State[tuple[int, ...]] = (1, 2)

    def go(self) -> Annotated[None, Action()]:
        pass


@spec(arithmetic=Invariant(lambda s: 1 + 1 == 2))
@dataclass
class ConstantInvariant:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        pass


list_is_no_tuple = Model(ListIsNoTuple, check_deadlock=False)
bool_arithmetic = Model(BoolArithmetic, check_deadlock=False)
powers = Model(Powers, check_deadlock=False)
negative_power = Model(NegativePower, check_deadlock=False)
nested = Model(Nested, check_deadlock=False)
constant_invariant = Model(ConstantInvariant, check_deadlock=False)


# get gives the default's type too: 2 is never the set {1}
@spec(apart=Invariant(lambda s: {}.get(0, 2) != {1}))
@dataclass
class Defaulted:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = self.n


defaulted = Model(Defaulted, check_deadlock=False)


# Python's integers have no bound; TLA+'s do, and tanny says so
@spec()
@dataclass
class Overflowed:
    n: State[int] = 2

    def square(self) -> Annotated[None, Action()]:
        if self.n < 10**12:
            self.n = self.n * self.n


overflowed = Model(Overflowed, check_deadlock=False)

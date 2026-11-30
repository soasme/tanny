"""A name defined twice is its last definition, as Python binds it.

Expected:
    counted: PASS
    doubled: PASS
    stepped: FAIL invariant small
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Ensures, Invariant, Model, Pure, State, spec


class Counter:
    pass


@spec()
@dataclass
class Counter:
    n: State[int] = 0

    def inc(self) -> Annotated[None, Action()]:
        if self.n < 2:
            self.n += 1


def double(x: int) -> int:
    return x


def double(x: int) -> Annotated[Pure[int], Ensures(lambda x, result: result == 2 * x)]:
    return x + x


@spec(small=Invariant(lambda s: s.n < 2))
@dataclass
class Stepper:
    n: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        self.n = 0

    def step(self) -> Annotated[None, Action()]:  # a method too, and not an Action given twice
        self.n += 1


stepped = Model(Counter)  # bound again below: never a model
stepped = Model(Stepper, check_deadlock=False)
counted = Model(Counter, check_deadlock=False)
doubled = Model(double, domains={int: range(3)})

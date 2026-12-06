"""A helper with a float parameter, which no checker checks: a call to it is
refused naming the parameter. tanny left the parameter out, and the call
was bad-arity, saying the helper takes 1 argument where it takes 2 (#4).
A helper whose parameters are all ints is called as before.

Expected:
    floats: ERROR unsupported
    ints: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


def held(until: int, now: float) -> bool:
    return until > now


def held_int(until: int, now: int) -> bool:
    return until > now


@spec(ok=Invariant(lambda s: held(2, s.now) or s.now >= 2))
@dataclass
class Floats:
    now: State[int] = 0

    def tick(self) -> Annotated[None, Action()]:
        if self.now < 3:
            self.now += 1


@spec(ok=Invariant(lambda s: held_int(2, s.now) or s.now >= 2))
@dataclass
class Ints:
    now: State[int] = 0

    def tick(self) -> Annotated[None, Action()]:
        if self.now < 3:
            self.now += 1


floats = Model(Floats)
ints = Model(Ints)

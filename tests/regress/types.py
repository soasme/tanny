"""Values Python cannot order, or a default not of its declared type.

Python fails where they are used (a TypeError); tanny refuses them, as
it refuses arithmetic on them, and never hands them to Manyan.

Expected:
    halve_model: ERROR unsupported
    capped: ERROR unsupported
    mixed: ERROR unsupported
    written: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated
from temporal_typing import Action, Constant, Invariant, Model, State, Where, spec

Nat = Annotated[int, Where(lambda n: n >= "x")]

def halve(n: Nat) -> int:
    return n // 2

@spec()
@dataclass
class Capped:
    cap: Constant[int] = None
    votes: State[int] = 0

    def vote(self) -> Annotated[None, Action()]:
        if self.votes >= self.cap:
            raise ValueError("closed")
        self.votes += 1

@spec()
@dataclass
class Mixed:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        if self.n < "a":
            self.n = 1

halve_model = Model(halve, domains={Nat: range(3)})
capped = Model(Capped, check_deadlock=False)
mixed = Model(Mixed, check_deadlock=False)


@spec(small=Invariant(lambda s: s.n <= 1))
@dataclass
class Written:
    n: State[int] = 0

    def reset(self) -> Annotated[None, Action()]:
        self.n = "p1"


written = Model(Written, check_deadlock=False)

"""Values Python cannot order or add, or a value not of its declared type.

Python fails where they are used (a TypeError); tanny refuses them, as
it refuses arithmetic on them, and never hands them to Manyan. A bool
is an int to Python, but not to TLA⁺: one stored as an int is refused.

Expected:
    halve_model: ERROR unsupported
    capped: ERROR unsupported
    mixed: ERROR unsupported
    written: ERROR unsupported
    flagged: ERROR unsupported
    answered: ERROR unsupported
    joined: ERROR unsupported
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


@spec()
@dataclass
class Flagged:
    n: State[int] = 0

    def set(self) -> Annotated[None, Action()]:
        self.n = self.n + 1 if self.n < 1 else True


def answer(n: int) -> bool:
    return ""


@spec()
@dataclass
class Joined:
    xs: State[tuple[int, ...]] = ()

    def grow(self) -> Annotated[None, Action()]:
        if len(self.xs) < 2:
            self.xs = len(self.xs) + (1,)


flagged = Model(Flagged, check_deadlock=False)
answered = Model(answer, domains={int: range(2)})
joined = Model(Joined, check_deadlock=False)

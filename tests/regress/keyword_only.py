"""A keyword-only parameter passed by position is a TypeError in Python. tanny
bound it, and could say PASS, in a function and in a Pure method.

Expected:
    ByFunction: ERROR unsupported
    ByMethod: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Invariant, Model, Pure, State, spec


def double(*, x: int) -> int:
    return x * 2


@spec(init=Init(lambda s: s.n == 0), ok=Invariant(lambda s: double(s.n) <= 2))
@dataclass
class Function:
    n: State[int]

    def go(self) -> Annotated[None, Action()]:
        self.n = 1


@spec(init=Init(lambda s: s.n == 0), ok=Invariant(lambda s: s.twice(s.n) <= 2))
@dataclass
class Method:
    n: State[int]

    def twice(self, *, x: int) -> Pure[int]:
        return x * 2

    def go(self) -> Annotated[None, Action()]:
        self.n = 1


ByFunction = Model(Function, check_deadlock=False)
ByMethod = Model(Method, check_deadlock=False)

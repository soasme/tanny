"""A parameter the body assigns: a local holding the argument until then.
tanny read the parameter wherever the body read the name, so
capped(3) was 3, not 2: a model wrong with no word of it (#5). So too a
Pure method's parameter and an action's.

Expected:
    helper: PASS
    pure: PASS
    action: PASS
    wrong: FAIL invariant same
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, Pure, State, spec


def capped(x: int) -> int:
    before = x
    x = x if x < 2 else 2
    x += before - before
    return x


@spec(same=Invariant(lambda s: s.m == min(s.n, 2)))
@dataclass
class Helper:
    n: State[int] = 0
    m: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        self.n += 1
        self.m = capped(self.n)


@spec(same=Invariant(lambda s: s.m == min(s.n, 2)))
@dataclass
class Purely:
    n: State[int] = 0
    m: State[int] = 0

    def capped(self, x: int) -> Pure[int]:
        x = x if x < 2 else 2
        return x

    def step(self) -> Annotated[None, Action()]:
        self.n += 1
        self.m = self.capped(self.n)


@spec(same=Invariant(lambda s: s.m == min(s.n, 2)))
@dataclass
class Acted:
    n: State[int] = 0
    m: State[int] = 0

    def step(self, k: int) -> Annotated[None, Action()]:
        self.n += k
        k = self.n
        k -= 0 if k < 2 else k - 2
        self.m = k


@spec(same=Invariant(lambda s: s.m == min(s.n, 1)))
@dataclass
class Wrong:
    n: State[int] = 0
    m: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        self.n += 1
        self.m = capped(self.n)


helper = Model(Helper, state_constraint=lambda s: s.n < 5)
pure = Model(Purely, state_constraint=lambda s: s.n < 5)
action = Model(Acted, domains={int: range(1, 3)}, state_constraint=lambda s: s.n < 5)
wrong = Model(Wrong, state_constraint=lambda s: s.n < 5)

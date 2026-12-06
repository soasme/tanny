"""A helper of no parameters, called as limit(): TLA+ calls a definition of
no parameters by its name alone, and tanny wrote limit(), which Manyan
could not parse (#7).

Expected:
    under: PASS
    over: FAIL invariant small
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


def limit() -> int:
    return 3


@spec(small=Invariant(lambda s: s.n <= limit()))
@dataclass
class Under:
    n: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        if self.n < limit():
            self.n += 1


@spec(small=Invariant(lambda s: s.n <= limit()))
@dataclass
class Over:
    n: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        if self.n <= limit():
            self.n += 1


under = Model(Under)
over = Model(Over)

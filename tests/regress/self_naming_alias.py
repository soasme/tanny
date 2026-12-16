"""A type that names itself through an alias: `int = State[int]` binds
int at import, and `State[int]` then reads, to tanny, State[State[...]]
without end, as `X = State[X]` would. Folding a role said twice into one
never ended: tanny gave no verdict (fuzz seed 20261222, a mutant of the
suite's conformance/declarations.py). It is refused.

Expected:
    model: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, State, spec

int = State[int]


@spec()
@dataclass
class Counter:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


model = Model(Counter)

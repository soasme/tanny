"""A state variable that is an object of a plain class.

Expected:
    model: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


class Counter:
    def __init__(self) -> None:
        self.count = 0

    def bump(self) -> None:
        self.count += 1


@spec(ok=Invariant(lambda s: s.n <= 2))
@dataclass
class Probe:
    counter: State[Counter] = None
    n: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        if self.n < 2:
            c = Counter()
            c.bump()
            self.n += c.count


model = Model(Probe, check_deadlock=False)

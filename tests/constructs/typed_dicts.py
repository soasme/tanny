"""A TypedDict as a state variable.

Expected:
    model: PASS
"""

from dataclasses import dataclass
from typing import Annotated, TypedDict

from temporal_typing import Action, Invariant, Model, State, spec


class Job(TypedDict):
    tries: int


@spec(ok=Invariant(lambda s: s.n <= 2))
@dataclass
class Probe:
    job: State[Job] = None
    n: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        if self.n < 2:
            job: Job = {"tries": self.n + 1}
            self.n = job["tries"]


model = Model(Probe, check_deadlock=False)

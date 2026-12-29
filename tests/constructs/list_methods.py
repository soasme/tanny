"""list methods: append, extend, pop, insert, remove, index, count, sort, reverse.

Expected:
    model: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(ok=Invariant(lambda s: s.done in (True, False)))
@dataclass
class Probe:
    done: State[bool] = False

    def step(self) -> Annotated[None, Action()]:
        xs = [3, 1]
        xs.append(2)
        xs.extend([1])
        xs.pop()
        xs.insert(0, 0)
        xs.remove(0)
        xs.sort()
        xs.reverse()
        self.done = xs.index(3) == 0 and xs.count(1) == 1


model = Model(Probe, check_deadlock=False)

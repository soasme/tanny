"""`self.v0 = self.v1`, then `self.v0.append(...)`: found by `make fuzz`,
SEED=20261231, run 6381. Python's `v1` changes too.

Expected:
    model: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import (Action, ActionInvariant, Ensures, Init, Invariant, Model, Modifies, Requires, State, implies, prime, spec,
                             unchanged)


K0 = tuple(list(range(-1, -2, 2)))
K1: list[int] = list(range(2, 0, -2))
K2 = -2

@spec(
    init=Init(lambda s: s.v0 == [] and s.v1 == [-2, 0]),
    inv0=Invariant(lambda s: s.tick <= 2 or True),
)
@dataclass
class S:
    v0: State[list[int]]
    v1: State[list[int]]
    tick: State[int] = 0

    def act0(self, p0: int, p1: int) -> Annotated[None, Action()]:
        if self.tick > 2:
            w0 = 0
            while w0 < 3:
                w0 += 1
                pass
            pass
            self.v0 = self.v1
            self.v0.append(sum(tuple(x for x in tuple(range(max(-4, min(4, K2)), max(-4, min(4, -2)))) if x > {}.get(K2, 0))))
        self.tick += 1

    def act1(self, p0: int, p1: int) -> Annotated[None, Action()]:
        if self.tick > 2:
            pass
        self.tick += 1


model = Model(S, domains={int: range(-1, 2)}, state_constraint=lambda s: (len(s.v0) <= 2 and all(-3 <= k <= 3 for k in s.v0)) and (len(s.v1) <= 2 and all(-3 <= k <= 3 for k in s.v1)) and s.tick <= 4, check_deadlock=False)

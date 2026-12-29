"""math's integer functions: gcd, isqrt, ceil.

Expected:
    model: PASS
"""

import math
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(ok=Invariant(lambda s: s.n <= 2))
@dataclass
class Probe:
    n: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        self.n = math.gcd(4, 6) if math.isqrt(5) == math.ceil(2) else 9


model = Model(Probe, check_deadlock=False)

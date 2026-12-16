"""An Init clause that mentions a variable without saying what it is: the
default is not taken where a clause mentions the variable (checker.md
§5.1), and `s.x >= 0` gives TLC no value to start from. tanny gave ERROR
internal (fuzz seed 20261218).

Expected:
    model: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Model, State, spec


@spec(non_neg=Init(lambda s: s.x >= 0))
@dataclass
class Counter:
    x: State[int] = 0

    def inc(self) -> Annotated[None, Action()]:
        if self.x >= 2:
            raise ValueError("done")
        self.x += 1


model = Model(Counter, check_deadlock=False)

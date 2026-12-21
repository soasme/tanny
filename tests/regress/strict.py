"""Integers past 2**31 - 1, which TLC cannot hold and TLA⁺ can (tanny check --strict).

``n`` starts two below TLC's largest integer and grows by one, so it
passes it: by default Manyan answers as TLC does, with its overflow
error, and Tanny gives ``ERROR unsupported``. With ``--strict`` the
answer is TLA⁺'s, integers up to 480 bits: ``n`` stays positive in each
state of the model.

Options: --strict

Expected:
    model: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(positive=Invariant(lambda s: s.n > 0))
@dataclass
class Grower:
    n: State[int] = 2**31 - 2

    def grow(self) -> Annotated[None, Action()]:
        self.n = self.n + 1


model = Model(Grower, check_deadlock=False, state_constraint=lambda s: s.n < 2**31 + 2)

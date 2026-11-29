"""An `or` reads its right side only when the left is false, as Python's
does; one that chooses initial or next states is TLA+'s disjunction.

Expected:
    guarded: PASS
    chosen: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Model, Requires, State, spec


@spec()
@dataclass
class Guarded:
    ok: State[bool] = True

    # {}[0] raises KeyError; Python never reads it while ok holds
    def touch(self) -> Annotated[None, Requires(lambda s: s.ok or {}[0] == 1), Action()]:
        self.ok = self.ok


@spec(start=Init(lambda s: s.n == 1 or s.n == 2))
@dataclass
class Chosen:
    n: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        self.n = self.n


guarded = Model(Guarded, check_deadlock=False)
chosen = Model(Chosen, check_deadlock=False)

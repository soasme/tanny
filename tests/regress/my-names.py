"""Python names that are TLA+ words, standard operators or tanny's own, in a
file whose name is no TLA+ identifier.

Expected:
    named: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Constant, Invariant, Model, State, spec


def Len(n: int) -> int:
    return n + 1


@spec(small=Invariant(lambda s: s.Init + s.Len + s.vars < 9 and Len(s.Init) > 0))
@dataclass
class Named:
    IF: Constant[int] = 2
    Init: State[int] = 0
    Len: State[int] = 0
    vars: State[int] = 0

    def Next(self) -> Annotated[None, Action()]:
        if self.Init < self.IF:
            self.Init += 1
        self.Len = self.Init
        self.vars = Len(0)


named = Model(Named, check_deadlock=False)

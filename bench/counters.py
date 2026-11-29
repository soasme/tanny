"""Five counters, each bumped by a body that loops over them all.

Expected:
    model: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec

N = 5
TOP = 7


@spec(bounded=Invariant(lambda s: all(0 <= c <= TOP for c in s.cs) and s.total == sum(s.cs)))
@dataclass
class Counters:
    cs: State[tuple[int, ...]] = (0,) * N
    total: State[int] = 0

    def bump(self, i: int) -> Annotated[None, Action()]:
        if self.cs[i] < TOP:
            out = []
            for j in range(len(self.cs)):
                out.append(self.cs[j] + 1 if j == i else self.cs[j])
            self.cs = tuple(out)
            total = 0
            for c in self.cs:
                total += c
            self.total = total


model = Model(Counters, domains={int: range(N)})

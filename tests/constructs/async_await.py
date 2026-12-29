"""An async action whose await lets another call run.

Expected:
    model: PASS
"""

import asyncio
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(ok=Invariant(lambda s: s.n <= 2))
@dataclass
class Probe:
    n: State[int] = 0

    async def step(self) -> Annotated[None, Action()]:
        if self.n < 2:
            seen = self.n
            await asyncio.sleep(0)
            self.n = seen + 1


model = Model(Probe, check_deadlock=False)

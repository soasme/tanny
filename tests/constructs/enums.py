"""An enum's members as a state variable's values.

Expected:
    model: PASS
"""

from dataclasses import dataclass
from enum import Enum
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


class Light(Enum):
    RED = 1
    GREEN = 2


@spec(ok=Invariant(lambda s: s.light in (Light.RED, Light.GREEN)))
@dataclass
class Probe:
    light: State[Light] = Light.RED

    def step(self) -> Annotated[None, Action()]:
        self.light = Light.GREEN if self.light == Light.RED else Light.RED


model = Model(Probe, check_deadlock=False)

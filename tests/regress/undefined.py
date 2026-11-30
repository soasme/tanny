"""A name nothing binds refuses each model of its file, the ones that do not
read it too: Python's NameError stops the module before any model is made.

Expected:
    fine: ERROR unknown-name
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, State, spec


@spec()
@dataclass
class Fine:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec()
@frozen  # noqa: F821
class Other:
    n: State[int] = 0


fine = Model(Fine, check_deadlock=False)

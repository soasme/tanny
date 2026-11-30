"""An operator of temporal_typing's the module never imports: Python's
NameError.

Expected:
    not_imported: ERROR unknown-name
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, ActionInvariant, Model, State, spec


@spec(kept=ActionInvariant(lambda s: unchanged(s.n)))  # noqa: F821
@dataclass
class NotImported:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


not_imported = Model(NotImported, check_deadlock=False)

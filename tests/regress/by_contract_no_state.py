"""A call taken by its contract, in a specification with no variable: each value
of its result is a step, so the one that fails an assertion is found.

Expected:
    no_state: FAIL assertion look
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, Opaque, spec


def flag() -> Annotated[bool, Opaque()]:
    return False


@spec()
@dataclass
class Read:
    def look(self) -> Annotated[None, Action()]:
        assert not flag()


no_state = Model(Read)

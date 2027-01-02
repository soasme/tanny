"""A value the stub allows that the code cannot take is a failure.

Expected:
    FAIL

Library:
    random.randint -> 0, 1, 2
"""

import random
from typing import TYPE_CHECKING, Annotated, Literal

roll = 0


def throw():
    global roll
    roll = random.randint(0, 2)
    assert roll != 2


if TYPE_CHECKING:
    from tanny import Opaque

    def randint(a: int, b: int) -> Annotated[Literal[0, 1, 2], Opaque(random.randint)]: ...

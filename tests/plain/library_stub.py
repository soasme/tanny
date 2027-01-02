"""A stub says what a call returns: a value of its hint.

Expected:
    PASS

Library:
    random.randint -> 0, 1, 2
"""

import random
from typing import TYPE_CHECKING, Annotated, Literal

roll = 0


def throw():
    global roll
    roll = random.randint(0, 2)


if TYPE_CHECKING:
    from tanny import Opaque

    def randint(a: int, b: int) -> Annotated[Literal[0, 1, 2], Opaque(random.randint)]: ...

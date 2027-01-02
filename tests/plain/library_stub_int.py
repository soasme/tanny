"""A result of int has no values to choose from.

Expected:
    ERROR missing-domain
"""

import random
from typing import TYPE_CHECKING, Annotated

roll = 0


def throw():
    global roll
    roll = random.randint(0, 2)


if TYPE_CHECKING:
    from tanny import Opaque

    def randint(a: int, b: int) -> Annotated[int, Opaque(random.randint)]: ...

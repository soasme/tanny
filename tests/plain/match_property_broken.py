"""State invariant catches a value produced by a match/case branch.

Expected:
    FAIL invariant too_high
"""

from typing import TYPE_CHECKING

n = 0


def step():
    global n
    match n:
        case 0:
            n = 1
        case 1:
            n = 2
        case _:
            n = 2


if TYPE_CHECKING:
    from tanny import always

    too_high = always(n <= 1)

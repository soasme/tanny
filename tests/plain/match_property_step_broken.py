"""Step property with prime() catches a jump in a match/case branch.

Expected:
    FAIL action-invariant by_one
"""

from typing import TYPE_CHECKING

n = 0


def step():
    global n
    match n:
        case 0:
            n = 2
        case _:
            n = 0


if TYPE_CHECKING:
    from tanny import always, prime

    by_one = always(prime(n) - n <= 1)

"""An invariant using a helper without a return hint catches a violation.

Expected:
    FAIL invariant too_small
"""

from typing import TYPE_CHECKING

n = 0


def _double(x):
    return x * 2


def step():
    global n
    if n < 2:
        n += 1


if TYPE_CHECKING:
    from tanny import always

    too_small = always(_double(n) <= 2)

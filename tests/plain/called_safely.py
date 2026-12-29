"""A function is called from outside with every value, however the module calls it.

Expected:
    FAIL runtime
"""

from typing import Literal

other = 0


def inverse(k: Literal[0, 1]) -> int:
    return 10 // k


def tick():
    global other
    other = inverse(1) - other

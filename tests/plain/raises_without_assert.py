"""A function with no state can still fail.

Expected:
    FAIL runtime
"""

from typing import Literal

other = 0


def tick():
    global other
    other = 1 - other


def inverse(k: Literal[0, 1]):
    return 10 // k

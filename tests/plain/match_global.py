"""A match pattern rebinds a global.

Expected:
    ERROR unsupported
"""

from typing import Literal

other = 0


def tick():
    global other
    other = 1 - other


n = 0


def take(k: Literal[0, 1]):
    global n
    match k:
        case n:
            pass


def check():
    assert n == 0

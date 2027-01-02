"""The user's bound: a Literal of the numbers to call with.

Expected:
    PASS
"""

from typing import Literal

total = 0


def add(n: Literal[1, 2]):
    global total
    total = (total + n) % 3

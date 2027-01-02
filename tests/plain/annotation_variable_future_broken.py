"""A Where written with every annotation postponed is the invariant of the variable: n reaches 3, and it holds 2 at most.

Expected:
    FAIL invariant n
"""

from __future__ import annotations

from typing import Annotated

from temporal_typing import Where

n: Annotated[int, Where(lambda v: v <= 2)] = 1


def step():
    global n
    if n < 3:
        n += 1

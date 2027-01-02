"""A Where written with every annotation postponed is the invariant of the variable: n is 3 at most, as it holds.

Expected:
    PASS
"""

from __future__ import annotations

from typing import Annotated

from temporal_typing import Where

n: Annotated[int, Where(lambda v: v <= 3)] = 1


def step():
    global n
    if n < 3:
        n += 1

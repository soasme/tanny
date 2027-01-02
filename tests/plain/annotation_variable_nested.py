"""A Where written inside another Annotated is the invariant of the variable: n is 3 at most, as it holds.

Expected:
    PASS
"""

from typing import Annotated

from temporal_typing import Where

n: Annotated[Annotated[int, Where(lambda v: v <= 3)], "a count"] = 1


def step():
    global n
    if n < 3:
        n += 1

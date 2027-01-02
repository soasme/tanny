"""A Where written inside another Annotated is the invariant of the variable: n reaches 3, and it holds 2 at most.

Expected:
    FAIL invariant n
"""

from typing import Annotated

from temporal_typing import Where

n: Annotated[Annotated[int, Where(lambda v: v <= 2)], "a count"] = 1


def step():
    global n
    if n < 3:
        n += 1

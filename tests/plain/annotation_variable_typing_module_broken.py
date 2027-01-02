"""A Where written as an attribute of typing is the invariant of the variable: n reaches 3, and it holds 2 at most.

Expected:
    FAIL invariant n
"""

import typing

from temporal_typing import Where

n: typing.Annotated[int, Where(lambda v: v <= 2)] = 1


def step():
    global n
    if n < 3:
        n += 1

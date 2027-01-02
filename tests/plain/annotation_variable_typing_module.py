"""A Where written as an attribute of typing is the invariant of the variable: n is 3 at most, as it holds.

Expected:
    PASS
"""

import typing

from temporal_typing import Where

n: typing.Annotated[int, Where(lambda v: v <= 3)] = 1


def step():
    global n
    if n < 3:
        n += 1

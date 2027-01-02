"""A Where written on the elements of a list is not the variable's own: refused, not skipped.

Expected:
    ERROR unsupported
"""

from typing import Annotated

from temporal_typing import Where

n: list[Annotated[int, Where(lambda v: v <= 2)]] = [1]


def step():
    global n
    if len(n) < 3:
        n.append(1)

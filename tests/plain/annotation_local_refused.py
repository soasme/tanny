"""A Where on a local variable is read by nothing, so it is refused.

Expected:
    ERROR unsupported
"""

from typing import Annotated

from temporal_typing import Where

n = 1


def step():
    global n
    limit: Annotated[int, Where(lambda v: v <= 2)] = 3
    if n < limit:
        n += 1

"""A Requires on a variable is read by nothing, so it is refused.

Expected:
    ERROR unsupported
"""

from typing import Annotated

from temporal_typing import Requires

n: Annotated[int, Requires(lambda: n < 3)] = 1


def step():
    global n
    if n < 3:
        n += 1

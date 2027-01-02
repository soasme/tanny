"""An annotation of a name that is bound to no value is read by nothing, so it is refused.

Expected:
    ERROR unsupported
"""

from typing import Annotated

from temporal_typing import Where

limit: Annotated[int, Where(lambda v: v <= 2)]
n = 1


def step():
    global n
    if n < 3:
        n += 1

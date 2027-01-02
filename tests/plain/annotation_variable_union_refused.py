"""A Where written inside Union is not the variable's own: refused, not skipped.

Expected:
    ERROR unsupported
"""

from typing import Annotated, Union

from temporal_typing import Where

n: Union[Annotated[int, Where(lambda v: v <= 2)], None] = 1


def step():
    global n
    if n < 3:
        n += 1

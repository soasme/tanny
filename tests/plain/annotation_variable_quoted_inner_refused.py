"""A Where written in quotes inside Optional is not the variable's own: refused, not skipped.

Expected:
    ERROR unsupported
"""

from typing import Annotated, Optional

from temporal_typing import Where

n: Optional["Annotated[int, Where(lambda v: v <= 2)]"] = 1


def step():
    global n
    n = 3 if n == 1 else 1

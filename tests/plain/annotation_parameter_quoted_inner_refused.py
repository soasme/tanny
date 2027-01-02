"""A Where written in quotes inside Optional on a parameter is not the parameter's own: refused, not skipped.

Expected:
    ERROR unsupported
"""

from typing import Annotated, Literal, Optional

from temporal_typing import Where

n = 0


def step(who: Optional["Annotated[Literal['a', 'b', 'c'], Where(lambda who: who != 'c')]"]):
    global n
    assert who != "c"
    n = 1 if n == 0 else 0

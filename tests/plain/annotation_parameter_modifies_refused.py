"""A Modifies on a parameter is read by nothing, so it is refused.

Expected:
    ERROR unsupported
"""

from typing import Annotated, Literal

from temporal_typing import Modifies

n = 1


def step(k: Annotated[Literal[0, 1], Modifies()]):
    global n
    n = k

"""A Modifies written before | None is not the return type's own: refused, not skipped.

Expected:
    ERROR unsupported
"""

from typing import Annotated

from temporal_typing import Modifies

n = 1


def step() -> Annotated[None, Modifies()] | None:
    global n
    if n < 3:
        n += 1

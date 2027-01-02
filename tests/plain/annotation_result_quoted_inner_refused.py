"""A Modifies written in quotes inside Optional is not the return type's own: refused, not skipped.

Expected:
    ERROR unsupported
"""

from typing import Annotated, Optional

from temporal_typing import Modifies

n = 1


def step() -> Optional["Annotated[None, Modifies()]"]:
    global n
    if n < 3:
        n += 1

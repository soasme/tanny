"""A Modifies written inside another Annotated is not the return type's own: refused, not skipped.

Expected:
    ERROR unsupported
"""

from typing import Annotated

from temporal_typing import Modifies

n = 1


def step() -> Annotated[Annotated[None, Modifies()], "a note"]:
    global n
    if n < 3:
        n += 1

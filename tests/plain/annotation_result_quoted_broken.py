"""A Modifies written in quotes is the write set: step changes n, which it does not name.

Expected:
    FAIL conformance
"""

from typing import Annotated

from temporal_typing import Modifies

n = 1


def step() -> "Annotated[None, Modifies()]":
    global n
    if n < 3:
        n += 1

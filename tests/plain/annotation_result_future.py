"""A Modifies written with every annotation postponed is the write set: step changes n, which it names.

Expected:
    PASS
"""

from __future__ import annotations

from typing import Annotated

from temporal_typing import Modifies

n = 1


def step() -> Annotated[None, Modifies("n")]:
    global n
    if n < 3:
        n += 1

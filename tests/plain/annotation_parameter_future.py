"""A Where written with every annotation postponed on a parameter leaves out the call with c, which the assert would fail.

Expected:
    PASS
"""

from __future__ import annotations

from typing import Annotated, Literal

from temporal_typing import Where

n = 0


def step(who: Annotated[Literal["a", "b", "c"], Where(lambda who: who != 'c')]):
    global n
    assert who != "c"
    n = 1 if n == 0 else 0

"""A Where written with every annotation postponed on a parameter lets the call with c be made, and the assert fails.

Expected:
    FAIL
"""

from __future__ import annotations

from typing import Annotated, Literal

from temporal_typing import Where

n = 0


def step(who: Annotated[Literal["a", "b", "c"], Where(lambda who: True)]):
    global n
    assert who != "c"
    n = 1 if n == 0 else 0

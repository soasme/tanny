"""A helper with no return hint that falls through infers T | None.

Expected:
    PASS
"""

from typing import Literal

val: int | None = None


def _pick(x: int):
    if x > 0:
        return x


def choose(k: Literal[0, 1, 2]):
    global val
    val = _pick(k)
    assert val is None or val in (1, 2)

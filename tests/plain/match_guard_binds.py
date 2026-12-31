"""Bindings from a failed guard persist into later cases.

Expected:
    PASS
"""

from typing import Literal

out = 0


def run(x: Literal[0, 1, 2]):
    global out
    match x:
        case y if y == 2:
            out = 2
        case _:
            assert y in (0, 1)
            out = y
    assert out in (0, 1, 2)

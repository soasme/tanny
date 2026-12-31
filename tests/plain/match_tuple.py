"""match/case over a tuple literal preserving per-element types.

Expected:
    PASS
"""

from enum import Enum
from typing import Literal


class Color(Enum):
    RED = 1
    GREEN = 2


color = Color.RED
n = 0


def step(ev: Literal["go", "reset"]):
    global color, n
    match (color, ev):
        case (Color.RED, "go"):
            color = Color.GREEN
            n = 1
        case (Color.GREEN, "reset"):
            color = Color.RED
            n = 0
        case _:
            pass
    assert (color == Color.RED and n == 0) or (color == Color.GREEN and n == 1)

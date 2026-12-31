"""OR patterns with and without bindings.

Expected:
    PASS
"""

from typing import Literal

tag = 0


def classify(k: Literal[0, 1, 2], v: Literal[10, 20]):
    global tag
    match (k, v):
        case (0, x) | (1, x):
            tag = x
        case (2, 10) | (2, 20):
            tag = 30
    assert tag in (0, 10, 20, 30)

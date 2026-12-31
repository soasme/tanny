"""Class patterns in match/case are refused as unsupported.

Expected:
    ERROR unsupported
"""

from typing import Literal

n = 0


def check(x: Literal[0, 1]):
    global n
    match x:
        case int(v):
            n = v

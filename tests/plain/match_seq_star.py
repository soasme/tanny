"""Sequence patterns with *rest match both lists and tuples; *rest is a list.

Expected:
    PASS
"""

from typing import Literal

seen = 0


def from_list(x: Literal[0, 1, 2]):
    global seen
    xs = [x, 1, 2]
    match xs:
        case [0, *rest]:
            assert rest == [1, 2]
            seen = 1
        case [head, *mid, last]:
            assert head in (1, 2)
            assert mid == [1]
            assert last == 2
            seen = 2


def from_tuple():
    global seen
    t = (1, 2, 3)
    match t:
        case (1, *rest):
            assert rest == [2, 3]
            seen = 3
        case _:
            assert False

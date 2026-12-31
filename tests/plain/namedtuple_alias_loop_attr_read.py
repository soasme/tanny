"""Reading a mutable field by attribute inside a for loop shares it.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class Box(NamedTuple):
    items: list[int]


done: bool = False


def go():
    global done
    if not done:
        b = Box([1])
        y: list[int] = []
        for _ in range(1):
            y = b.items
        b.items.append(2)
        assert len(y) == 1
        done = True

"""A NamedTuple built from a state dict inside a while loop shares it.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class DBox(NamedTuple):
    d: dict[str, int]


d: dict[str, int] = {}


def add():
    if len(d) == 0:
        i = 0
        while i < 1:
            b = DBox(d)
            b.d["k"] = 1
            i += 1
        assert len(d) == 0

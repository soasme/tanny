"""A NamedTuple built from a state dict shares it, as in Python.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class DBox(NamedTuple):
    d: dict[str, int]


d: dict[str, int] = {}


def add():
    if len(d) == 0:
        b = DBox(d)
        b.d["k"] = 1
        assert len(d) == 0

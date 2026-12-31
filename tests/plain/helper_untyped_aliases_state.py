"""Mutating state after binding an alias through an untyped helper.

Expected:
    ERROR unsupported
"""

items: list[int] = []


def _id(xs):
    return xs


def add():
    if len(items) == 0:
        y = _id(items)
        items.append(1)
        assert len(y) == 0

"""Mutating a list returned by an untyped helper shares state in Python.

Expected:
    ERROR unsupported
"""

items: list[int] = []


def _id(xs):
    return xs


def add():
    if len(items) == 0:
        y = _id(items)
        y.append(1)
        assert len(items) == 0

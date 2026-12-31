"""Storing the result of an untyped helper returning state shares it across actions.

Expected:
    ERROR unsupported
"""

items: list[int] = []
other: list[int] = []


def _id(xs):
    return xs


def link():
    global other
    if len(items) == 0:
        other = _id(items)


def add():
    if len(items) == 0:
        items.append(1)
        assert len(other) == 0

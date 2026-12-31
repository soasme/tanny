"""Aliasing a local list through an untyped helper and mutating the original.

Expected:
    ERROR unsupported
"""

n = 0


def _id(xs):
    return xs


def step():
    global n
    if n == 0:
        xs = [1]
        y = _id(xs)
        xs.append(2)
        assert len(y) == 1
        n = 1

"""An untyped helper that mutates its list argument in place is refused.

Expected:
    ERROR unsupported
"""

items: list[int] = []


def _push(xs):
    xs.append(1)
    return len(xs)


def step():
    if len(items) == 0:
        n = _push(items)
        assert len(items) == 0
        assert n == 1

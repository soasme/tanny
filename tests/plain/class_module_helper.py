"""A class that calls a helper of module state is refused, not passed.

Expected:
    ERROR unsupported
"""

xs: list[int] = []


def push():
    if not xs:
        xs.append(1)


def _size() -> int:
    return len(xs)


class Box:
    def __init__(self):
        self.n = 0

    def inc(self):
        self.n = _size()
        assert self.n < 1

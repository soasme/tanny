"""Aliasing a module object to a local name is refused.

Expected:
    ERROR unsupported
"""


class Box:
    def __init__(self):
        self.n = 0

    def inc(self):
        self.n = 1 - self.n


box = Box()


def step():
    other = box
    other.inc()

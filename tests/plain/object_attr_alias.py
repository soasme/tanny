"""Aliasing a mutable attribute of a module object is refused.

Expected:
    ERROR unsupported
"""


class Box:
    def __init__(self):
        self.xs: list[int] = []

    def add(self):
        if len(self.xs) < 2:
            self.xs.append(1)


box = Box()


def step():
    ys = box.xs
    if len(ys) < 2:
        ys.append(1)

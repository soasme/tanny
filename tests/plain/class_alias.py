"""A local alias of a mutable attribute shares it.

Expected:
    ERROR unsupported
"""


class Box:
    def __init__(self):
        self.xs: list[int] = []

    def add(self):
        ys = self.xs
        if len(ys) < 2:
            ys.append(1)

    def check(self):
        assert len(self.xs) < 2

"""A mutable class attribute is shared across instances and refused.

Expected:
    ERROR unsupported
"""


class Box:
    xs: list[int] = []

    def add(self):
        if len(self.xs) < 2:
            self.xs.append(1)

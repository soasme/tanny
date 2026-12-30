"""A class with a dunder method other than __init__ is refused.

Expected:
    ERROR unsupported
"""


class Box:
    def __init__(self):
        self.n = 0

    def __setattr__(self, name, value):
        pass

    def inc(self):
        self.n = 1 - self.n

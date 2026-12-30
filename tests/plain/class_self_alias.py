"""Assigning self to another name hides writes to self.

Expected:
    ERROR unsupported
"""


class Box:
    def __init__(self):
        self.n = 0

    def inc(self):
        other = self
        other.n += 1

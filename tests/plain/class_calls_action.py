"""A public method calling another public method is refused.

Expected:
    ERROR unsupported
"""


class Box:
    def __init__(self):
        self.n = 0

    def step(self):
        self.n = 1 - self.n

    def go(self):
        self.step()

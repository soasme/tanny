"""A plain class method violates an assertion.

Expected:
    FAIL assertion
"""


class Counter:
    def __init__(self):
        self.n = 2

    def dec(self):
        self.n -= 1
        assert self.n >= 1

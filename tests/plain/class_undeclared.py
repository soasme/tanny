"""Writing an attribute that __init__ did not set is refused.

Expected:
    ERROR unsupported
"""


class Box:
    def __init__(self):
        self.n = 0

    def mark(self):
        self.extra = 1

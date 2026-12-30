"""A plain class method raises instead of returning early.

Expected:
    FAIL assertion
"""


class Gate:
    def __init__(self):
        self.open = False

    def enter(self):
        if not self.open:
            raise ValueError("closed")

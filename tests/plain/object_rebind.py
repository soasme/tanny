"""Rebinding a module object under global is refused.

Expected:
    ERROR unsupported
"""


class Box:
    def __init__(self):
        self.n = 0


box = Box()


def reset():
    global box
    box = Box()

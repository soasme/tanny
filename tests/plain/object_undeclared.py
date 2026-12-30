"""Writing an undeclared attribute on a module object is refused.

Expected:
    ERROR unsupported
"""


class Box:
    def __init__(self):
        self.n = 0


box = Box()


def mark():
    box.extra = 1

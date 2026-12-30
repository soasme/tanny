"""Two module objects of the same class have independent state.

Expected:
    PASS
"""


class Box:
    def __init__(self):
        self.n = 0

    def inc(self):
        if self.n >= 1:
            return
        self.n += 1


a = Box()
b = Box()


def inc_a():
    a.inc()


def inc_b():
    b.inc()
    assert a.n <= 1 and b.n <= 1

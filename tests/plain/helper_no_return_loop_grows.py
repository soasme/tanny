"""A helper with no return hint, called in a loop that is translated again as
a local's type grows.

Expected:
    PASS
"""


def _double(k):
    return k * 2


def check():
    xs = []
    for i in range(3):
        xs.append(_double(i))
    assert xs == [0, 2, 4]

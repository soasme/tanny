"""A recursive helper without a return hint is refused.

Expected:
    ERROR unsupported
"""

n = 0


def _down(k):
    if k <= 0:
        return 0
    return _down(k - 1)


def step():
    global n
    n = _down(2)

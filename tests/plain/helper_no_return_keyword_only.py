"""A helper without a return hint and a keyword-only parameter is refused.

Expected:
    ERROR unsupported
"""

n = 0


def _double(*, x: int):
    return x * 2


def step():
    global n
    if n < 2:
        n = _double(1)

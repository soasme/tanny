"""An action computes with a helper's value.

Expected:
    PASS
"""

n = 0


def _next(value: int) -> int:
    return (value + 1) % 3


def step():
    global n
    n = _next(n)
    assert n < 3

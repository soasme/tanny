"""An assertion using a helper without a return hint fails when violated.

Expected:
    FAIL assertion
"""

n = 0


def _add(a, b):
    return a + b


def step():
    global n
    if n < 2:
        n = _add(n, 1)
    assert _add(n, 0) < 2

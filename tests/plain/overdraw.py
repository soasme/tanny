"""No guard: the third take breaks the assertion, after two.

Expected:
    FAIL assertion
"""

free = 2


def take():
    global free
    free -= 1
    assert free >= 0

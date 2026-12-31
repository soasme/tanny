"""probe

Expected:
    XXX
"""


def _e(a, b):
    return a == b


def f():
    assert _e(1, 1)
    assert not _e(True, 1)

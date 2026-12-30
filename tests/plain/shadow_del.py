"""A `del` in code never run still makes the name the function's own, so the
read above it raises: it is not the module's value.

Expected:
    ERROR unsupported
"""

count = 0


def tick():
    global count
    count = 1 - count


def look():
    assert count < 2
    return
    del count

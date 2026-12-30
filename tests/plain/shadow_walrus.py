"""`:=` makes the name the function's own, so the read above it raises.

Expected:
    ERROR unsupported
"""

count = 0


def tick():
    global count
    count = 1 - count


def look():
    assert count < 2
    if (count := 1) > 0:
        return

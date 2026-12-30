"""Which branch of an import runs is not known by reading.

Expected:
    ERROR unsupported
"""

try:
    import not_there

    LIMIT = 2
except ImportError:
    LIMIT = 1

count = 0


def tick():
    global count
    count = 1 - count


def look():
    assert count < LIMIT

"""A function's own name hides the module's, state or not.

Expected:
    PASS
"""

LIMIT = 2
count = 0


def add():
    global count
    if count < LIMIT:
        count += 1


def look():
    count = 7
    LIMIT = count + 1
    assert LIMIT == 8


def check():
    assert 0 <= count <= LIMIT

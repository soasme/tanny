"""A function that only reads the state is checked too.

Expected:
    FAIL assertion
"""

count = 0


def add():
    global count
    if count < 2:
        count += 1


def check():
    assert count < 2

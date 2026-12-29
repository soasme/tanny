"""A function reaches the state by no name of it.

Expected:
    ERROR unsupported
"""

other = 0


def tick():
    global other
    other = 1 - other


free = 0


def take():
    globals()["free"] = 1


def check():
    assert free == 0

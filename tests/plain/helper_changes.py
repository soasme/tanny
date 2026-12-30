"""A helper changes the list it is given.

Expected:
    ERROR unsupported
"""

other = 0


def tick():
    global other
    other = 1 - other


xs: list[int] = []


def _add(into):
    into.append(1)


def add():
    if len(xs) < 2:
        _add(xs)


def check():
    assert len(xs) < 2

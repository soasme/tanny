"""A default holds the state's list.

Expected:
    ERROR unsupported
"""

other = 0


def tick():
    global other
    other = 1 - other


xs: list[int] = []


def _size(into=xs):
    return len(into)


def add():
    if len(xs) < 2:
        xs.append(1)


def check():
    assert _size() < 2

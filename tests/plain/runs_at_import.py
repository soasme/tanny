"""A statement that runs at import changes the initial state.

Expected:
    ERROR unsupported
"""

other = 0


def tick():
    global other
    other = 1 - other


xs: set[int] = set()
xs.add(1)


def check():
    assert not xs


def add():
    xs.add(2)

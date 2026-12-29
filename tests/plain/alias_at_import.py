"""A second name of a list at import shares it.

Expected:
    ERROR unsupported
"""

other = 0


def tick():
    global other
    other = 1 - other


xs: list[int] = []
ys = xs


def add():
    if len(xs) < 2:
        xs.append(1)


def check():
    assert len(ys) < 2

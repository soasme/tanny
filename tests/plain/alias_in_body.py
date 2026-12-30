"""A second name of a list in a function shares it.

Expected:
    ERROR unsupported
"""

other = 0


def tick():
    global other
    other = 1 - other


xs: list[int] = []


def add():
    ys = xs
    if len(ys) < 2:
        ys.append(1)


def check():
    assert len(xs) < 2

"""A function of another module of the user's changes the list.

Expected:
    ERROR unsupported
"""

other = 0


def tick():
    global other
    other = 1 - other


from lib.config import grow, xs


def add():
    grow()


def check():
    assert not xs

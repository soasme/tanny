"""Assigned without global, the name is the function's own: Python raises.

Expected:
    ERROR unsupported
"""

other = 0


def tick():
    global other
    other = 1 - other


free = 2


def take():
    free -= 1

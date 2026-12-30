"""Assigned without global, the name is the function's own: reading it first
raises.

Expected:
    FAIL runtime
"""

other = 0


def tick():
    global other
    other = 1 - other


free = 2


def take():
    free -= 1

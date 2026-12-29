"""A class's method writes module state.

Expected:
    ERROR unsupported
"""

other = 0


def tick():
    global other
    other = 1 - other


free = 0


class Pool:
    def take(self):
        global free
        free += 1


def check():
    assert free == 0

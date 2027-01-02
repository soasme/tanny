"""A call made for its effect is refused: what it changes is unknown.

Expected:
    ERROR unsupported
"""

import time

n = 0


def step():
    global n
    time.sleep(0)
    n = 1 - n

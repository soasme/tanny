"""A function imported by name is called as a library function too.

Expected:
    PASS

Library:
    math.isnan -> False, True
"""

from math import isnan

n = 0
odd = False


def step():
    global n, odd
    n = (n + 1) % 3
    odd = isnan(n)

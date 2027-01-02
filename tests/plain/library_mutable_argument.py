"""A call given a list may change it: refused.

Expected:
    ERROR unsupported
"""

import math

xs: list[int] = []


def step():
    if math.isnan(xs):
        xs.append(1)
    else:
        xs.clear()

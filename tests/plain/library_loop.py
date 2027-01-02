"""A loop would call it again and again, each a choice: refused.

Expected:
    ERROR unsupported
"""

import os.path

n = 0


def step():
    global n
    for _ in range(2):
        if os.path.exists("x"):
            n = (n + 1) % 3

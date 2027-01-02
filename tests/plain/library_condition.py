"""A library call in a condition branches the step, each branch a state.

Expected:
    PASS

Library:
    os.path.isdir -> False, True
"""

import os.path

n = 0


def step():
    global n
    if os.path.isdir("d"):
        n = (n + 1) % 4
    else:
        n = (n + 2) % 4

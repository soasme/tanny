"""A helper may be called twice in one step, so only an action calls it.

Expected:
    ERROR unsupported
"""

import os.path

n = 0


def _ready(path: str) -> bool:
    return os.path.exists(path)


def step():
    global n
    if _ready("x"):
        n = 1 - n

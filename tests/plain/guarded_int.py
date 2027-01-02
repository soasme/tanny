"""The guard that opens the function is the numbers to call with.

Expected:
    PASS
"""

AMOUNTS = (1, 2)
total = 0


def add(n: int):
    global total
    if n not in AMOUNTS:
        return
    total = (total + n) % 3

"""A guard joined by and lets other values through: no domain.

Expected:
    ERROR missing-domain
"""

count = 0


def bump(n, ready: bool):
    global count
    if n not in (1, 2) and ready:
        return
    count += n

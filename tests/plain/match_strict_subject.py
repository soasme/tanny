"""A failing subject expression raises even when matched by wildcard _.

Expected:
    FAIL runtime
"""

n = 0


def boom():
    global n
    match 1 // n:
        case _:
            pass

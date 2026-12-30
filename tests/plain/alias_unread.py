"""A second name of a state list that no function reads still changes with it.

Expected:
    ERROR unsupported
"""

ys = [0]
zs = ys


def add():
    if len(ys) < 2:
        ys.append(1)

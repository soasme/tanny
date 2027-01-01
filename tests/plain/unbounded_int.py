"""An int with no guard or Literal has no values to call with.

Expected:
    ERROR missing-domain
"""

total = 0


def add(n: int):
    global total
    total += n

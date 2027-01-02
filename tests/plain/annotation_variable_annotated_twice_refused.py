"""A name annotated twice has one annotation read, so it is refused.

Expected:
    ERROR unsupported
"""

from typing import Annotated

from temporal_typing import Where

n: Annotated[int, Where(lambda v: v <= 2)]
n: int = 1


def step():
    global n
    if n < 3:
        n += 1

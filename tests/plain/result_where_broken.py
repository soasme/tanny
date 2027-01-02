"""A Where on the result of a function: the count is 0 or more, and is not 2.

Expected:
    FAIL conformance
"""

from typing import Annotated

from temporal_typing import Where

n = 0


def count() -> Annotated[int, Where(lambda result: result < 2)]:
    return n


def up():
    global n
    if n < 2:
        n += 1

"""An alias of an Annotated type, its Where read by nothing in a state's place, is refused.

Expected:
    ERROR unsupported
"""

from typing import Annotated

from temporal_typing import Where

Count = Annotated[int, Where(lambda v: v <= 2)]
n: Count = 1


def step():
    global n
    if n < 3:
        n += 1

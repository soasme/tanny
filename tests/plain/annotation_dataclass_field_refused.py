"""A Where on a field of a dataclass is read by nothing, so it is refused.

Expected:
    ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Where


@dataclass
class Box:
    n: Annotated[int, Where(lambda v: v <= 2)] = 1


box = Box()
free = 1


def step():
    global free
    free = 2 if free == 1 else 1

"""A Where with no value is refused, not skipped.

Expected:
    ERROR unsupported
"""

from typing import Annotated, Literal, Optional

from temporal_typing import Modifies, Where

free: Annotated[int, Where(lambda v: v >= 1)]
free = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]) -> None:
    global free
    if free == 0 or who in held:
        return
    held.add(who)
    free -= 1


def give(who: Literal["a", "b", "c"]):
    global free
    if who not in held:
        return
    held.remove(who)
    free += 1

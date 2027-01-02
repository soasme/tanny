"""Modifies names a constant, which nothing changes.

Expected:
    ERROR bad-write
"""

from typing import Annotated, Literal

from temporal_typing import Modifies

free = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]) -> Annotated[None, Modifies("free", "held", "LIMIT")]:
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


LIMIT = 2

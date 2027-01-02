"""A Where on a parameter leaves out the values that fail it.

Expected:
    PASS
"""

from typing import Annotated, Literal

from temporal_typing import Where

free = 2
held: set[str] = set()


def take(who: Annotated[Literal["a", "b", "c"], Where(lambda who: who != "c")]):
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

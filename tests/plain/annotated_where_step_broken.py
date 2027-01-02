"""A Where on a variable that a call breaks, after the first state.

Expected:
    FAIL invariant free
"""

from typing import Annotated, Literal

from temporal_typing import Where

free: Annotated[int, Where(lambda free: free > 0)] = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]):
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

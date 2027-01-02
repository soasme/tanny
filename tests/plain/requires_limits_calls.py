"""Requires leaves out the calls that fail it: c is never reserved.

Expected:
    PASS
"""

from typing import Annotated, Literal

from temporal_typing import Requires

free = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]) -> Annotated[None, Requires(lambda who: who != "c")]:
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

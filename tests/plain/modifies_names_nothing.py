"""Modifies names what is no variable at all.

Expected:
    ERROR unknown-name
"""

from typing import Annotated, Literal

from temporal_typing import Modifies

free = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]) -> Annotated[None, Modifies("free", "held", "nope")]:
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

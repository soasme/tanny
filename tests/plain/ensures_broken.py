"""An Ensures that a call fails: a call that changes nothing leaves free as it was.

Expected:
    FAIL conformance
"""

from typing import Annotated, Literal

from temporal_typing import Ensures, prime

free = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]) -> Annotated[None, Ensures(lambda who: prime(free) < free)]:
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

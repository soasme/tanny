"""The pool with a redundant invariant and the write sets its functions have: the same 7 states as pool.py.

Expected:
    PASS
"""

from typing import Annotated, Literal

from temporal_typing import Modifies, Where

free: Annotated[int, Where(lambda free: 0 <= free <= 2)] = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]) -> Annotated[None, Modifies("free", "held")]:
    global free
    if free == 0 or who in held:
        return
    held.add(who)
    free -= 1


def give(who: Literal["a", "b", "c"]) -> Annotated[None, Modifies("free", "held")]:
    global free
    if who not in held:
        return
    held.remove(who)
    free += 1

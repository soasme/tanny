"""The pool without its duplicate guard: the same caller takes twice, and the slots no longer sum.

Expected:
    FAIL assertion
"""

from typing import Literal

free = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]):
    global free
    if free == 0:
        return
    held.add(who)
    free -= 1
    assert free + len(held) == 2


def give(who: Literal["a", "b", "c"]):
    global free
    if who not in held:
        return
    held.remove(who)
    free += 1
    assert free <= 2

"""The pool with its duplicate guard: free and held slots sum to the capacity.

Expected:
    PASS
"""

from typing import Literal

free = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]):
    global free
    if free == 0 or who in held:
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

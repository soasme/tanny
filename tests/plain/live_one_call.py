"""Fairness of one call assumes less than of some call.

Expected:
    FAIL property returned
"""

from typing import TYPE_CHECKING, Literal

free = 2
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


if TYPE_CHECKING:
    from tanny import always, eventually, fair, leads_to, strong_fair

    returned = leads_to(free == 0, free > 0)
    fair(give("a"))

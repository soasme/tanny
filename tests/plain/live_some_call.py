"""Some take is made, and given back: fairness of some call of each.

Expected:
    PASS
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

    busy = eventually(free < 2)
    returned = leads_to(free == 0, free > 0)
    fair(take)
    fair(give)

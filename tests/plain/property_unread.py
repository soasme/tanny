"""A line of the block that is not read is never skipped.

Expected:
    ERROR unsupported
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
    from tanny import always

    never_over = always(free <= 2)
    free <= 2

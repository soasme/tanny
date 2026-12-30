"""Properties of every step: a call that changes nothing is no step.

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
    from tanny import always, prime

    by_one = always(prime(free) - free in (-1, 1))
    one_at_a_time = always(len(prime(held) ^ held) == 1)

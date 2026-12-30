"""Properties that hold, of the state, a constant and a helper.

Expected:
    PASS
"""

from typing import TYPE_CHECKING, Literal

SIZE = 2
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


def _used(of: set[str]) -> int:
    return len(of)


if TYPE_CHECKING:
    from tanny import always

    never_over = always(free <= SIZE)
    counted = always(free + _used(held) == SIZE)
    known = always(all(who in {'a', 'b', 'c'} for who in held))

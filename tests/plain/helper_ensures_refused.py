"""An Ensures on a helper, which nothing would check.

Expected:
    ERROR unsupported
"""

from typing import Annotated, Literal

from temporal_typing import Ensures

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


def _twice(n: int) -> Annotated[int, Ensures(lambda n, result: result == 2 * n)]:
    return n * 2

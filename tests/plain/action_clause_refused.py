"""Action in code: the body is the transition, so the clause is refused.

Expected:
    ERROR unsupported
"""

from typing import Annotated, Literal

from temporal_typing import Action

free = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]) -> Annotated[None, Action(lambda s: True)]:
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

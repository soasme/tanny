"""The pool guarded by a module list that no function writes: a constant, so its values are the domain.

Expected:
    PASS
"""

USERS = ["a", "b", "c"]
free = 2
held: set[str] = set()


def take(who):
    global free
    if who not in USERS or free == 0 or who in held:
        return
    held.add(who)
    free -= 1


def give(who: str):
    global free
    if who not in USERS or who not in held:
        return
    held.remove(who)
    free += 1
    assert free <= 2

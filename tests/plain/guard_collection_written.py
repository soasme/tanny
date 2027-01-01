"""A guard's list that an action writes is state: no domain.

Expected:
    ERROR missing-domain
"""

USERS = ["a", "b"]
free = 2


def take(who):
    global free
    if who not in USERS or free == 0:
        return
    free -= 1


def retire():
    USERS.pop()

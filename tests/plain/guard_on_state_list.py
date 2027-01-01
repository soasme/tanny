"""A guard on a module list tests state, which can change: no domain, and the error says so.

Expected:
    ERROR missing-domain
"""

USERS = ["a", "b"]
count = 0


def bump(who):
    global count
    if who not in USERS:
        return
    count += 1

"""A guard after another statement does not bound the call: the value reaches that statement.

Expected:
    ERROR missing-domain
"""

VALUES = (1, 2)
count = 0


def bump(n):
    global count
    count += 1
    if n not in VALUES:
        return

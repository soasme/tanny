"""A dict is state, and a constant is no state.

Expected:
    PASS
"""

from typing import Literal

LIMIT = 2
balance = {"a": 0, "b": 0}


def deposit(who: Literal["a", "b"]):
    if balance[who] == LIMIT:
        return
    balance[who] += 1
    assert balance[who] <= LIMIT

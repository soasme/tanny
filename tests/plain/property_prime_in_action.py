"""prime in an action is a name Python does not bind, whatever the block imports.

Expected:
    ERROR unknown-name
"""

from typing import TYPE_CHECKING

n = 0


def step():
    global n
    n = 1
    assert prime(n) == 1


if TYPE_CHECKING:
    from tanny import always, prime

    same = always(prime(n) >= n)

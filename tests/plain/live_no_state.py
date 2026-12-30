"""A module that changes nothing has no step to be fair to. tanny gave this
ERROR internal: Manyan rejects a fairness over no variables.

Expected:
    PASS
"""

from typing import TYPE_CHECKING, Literal

n = 0


def act0(k: Literal[0, 1]):
    assert n == 0


if TYPE_CHECKING:
    from tanny import fair, leads_to

    q = leads_to(n >= 2, n == 0)
    fair(act0(0))

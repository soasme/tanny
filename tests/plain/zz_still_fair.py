"""Probe.

Expected:
    PASS
"""

from typing import TYPE_CHECKING, Literal

n = 0


def act0(k: Literal[0, 1]):
    assert n == 0


if TYPE_CHECKING:
    from tanny import always, eventually, fair, leads_to, strong_fair

    q = leads_to(n >= 2, n == 0)
    fair(act0(0))

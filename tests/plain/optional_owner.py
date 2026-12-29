"""A value that may be None, and a parameter that may be.

Expected:
    PASS
"""

from typing import Literal

owner: str | None = None


def take(who: Literal["a", "b"]):
    global owner
    if owner is None:
        owner = who


def give(who: Literal["a", "b"] | None):
    global owner
    if owner != who:
        return
    owner = None

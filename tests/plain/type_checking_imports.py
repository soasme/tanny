"""Imports for a type checker alone are passed over.

Expected:
    PASS
"""

from typing import TYPE_CHECKING, Literal

if TYPE_CHECKING:
    from collections.abc import Iterator

count = 0


def tick(k: Literal[0, 1]):
    global count
    count = k
    assert count < 2

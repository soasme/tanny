"""A name bound only for a type checker is not bound when run.

Expected:
    ERROR unsupported
"""

from typing import TYPE_CHECKING

if TYPE_CHECKING:
    LIMIT = 2

count = 0


def tick():
    global count
    count = 1 - count


def look():
    assert count < LIMIT

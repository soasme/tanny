"""A stateless action that calls a helper that asserts.

Expected:
    ERROR unsupported
"""

from typing import Literal

other = 0


def tick():
    global other
    other = 1 - other


def _must(k):
    assert k == 0


def use(k: Literal[0, 1]):
    _must(k)

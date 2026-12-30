"""Referencing a nonexistent Enum member is ERROR unknown-name.

Expected:
    ERROR unknown-name
"""

from enum import Enum


class Color(Enum):
    RED = 1
    GREEN = 2


c = Color.RED


def step():
    global c
    c = Color.BLUE

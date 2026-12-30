"""Methods inside an Enum body are refused as ERROR unsupported.

Expected:
    ERROR unsupported
"""

from enum import Enum


class Color(Enum):
    RED = 1
    GREEN = 2

    def label(self) -> str:
        return self.name


c = Color.RED


def step():
    global c
    c = Color.GREEN

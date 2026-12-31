"""Storing a NamedTuple holding a state list in a state list shares it.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class Box(NamedTuple):
    items: list[int]


items: list[int] = []
xs: list[Box] = []


def store():
    if len(xs) == 0:
        xs.append(Box(items))


def mutate():
    if len(items) == 0:
        items.append(1)


def check():
    if len(xs) == 1:
        assert len(xs[0].items) == 0

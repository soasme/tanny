"""Storing a NamedTuple holding a state list in a state dict shares it.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class Box(NamedTuple):
    items: list[int]


items: list[int] = []
d: dict[str, Box] = {}


def store():
    if len(d) == 0:
        d["k"] = Box(items)


def mutate():
    if len(items) == 0:
        items.append(1)


def check():
    if "k" in d:
        assert len(d["k"].items) == 0

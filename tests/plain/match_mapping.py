"""Mapping patterns match dicts with extra keys and bind **rest.

Expected:
    PASS
"""

from typing import Literal

val = 0


def step(k: Literal["a", "b"]):
    global val
    d = {"a": 1, "b": 2, "c": 3}
    match (k, d):
        case ("a", {"a": v, **rest}):
            assert v == 1
            assert rest == {"b": 2, "c": 3}
            val = 1
        case ("b", {"b": v, "c": 3}):
            val = v
        case _:
            assert False

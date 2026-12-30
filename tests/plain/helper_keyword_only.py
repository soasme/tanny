"""A helper's keyword-only parameter passed by position is a TypeError in
Python. tanny 0.14 bound it and could say PASS.

Expected:
    ERROR unsupported
"""


def _double(*, x: int) -> int:
    return x * 2


n = 0


def go() -> None:
    global n
    if n < 3:
        n = _double(1)

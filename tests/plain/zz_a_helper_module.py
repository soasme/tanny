"""Probe: Python fails.

Expected:
    FAIL
"""

def _same(xs: list[int]) -> list[int]:
    return xs


items: list[int] = []


def go() -> None:
    h = _same(items)
    if not h:
        h.append(1)
    assert items == []

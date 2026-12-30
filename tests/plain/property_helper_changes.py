"""A predicate whose helper changes what it is given is refused.

Expected:
    ERROR unsupported
"""

from typing import TYPE_CHECKING, Literal

xs: list[int] = []


def _add(into: list[int], k: int) -> None:
    into.append(k)


def clear():
    xs.clear()


def push(k: Literal[0, 1]):
    if not xs:
        xs.append(k)


if TYPE_CHECKING:
    from tanny import always

    empty = always(_add(xs, 1) is None and len(xs) == 0)

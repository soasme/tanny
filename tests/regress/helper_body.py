"""A module-level helper whose body tanny refuses: the body's diagnostic,
at its line, and not Manyan's error at the call (tanny#2).

Expected:
    refused: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, Requires, State, prime, spec


def add(items: tuple[tuple[int, ...], ...], item: tuple[int, ...]) -> tuple[tuple[int, ...], ...]:
    return tuple(sorted({*items, item}))


@spec()
@dataclass
class Refused:
    items: State[tuple[tuple[int, ...], ...]] = ()

    def put(self, x: int) -> Annotated[None, Requires(lambda s, x: len(s.items) < 2), Action(lambda s, x: prime(s.items) == add(s.items, (x, 0)))]: ...


refused = Model(Refused, domains={int: range(0, 2)}, check_deadlock=False)

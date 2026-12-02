"""Helpers imported from another module, called by their own name and by
another, from a predicate and from a body; and one whose body tanny refuses,
reported at its line in its own module (tanny#1).

Expected:
    imported: PASS
    renamed: PASS
    refused: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from helper_lib import bump
from helper_lib import bump as up
from helper_lib import ordered
from temporal_typing import Action, Invariant, Model, Requires, State, prime, spec


@spec(small=Invariant(lambda s: bump(s.x) <= 4))
@dataclass
class Imported:
    x: State[int] = 0

    def step(self) -> Annotated[None, Requires(lambda s: s.x < 3), Action(lambda s: prime(s.x) == bump(s.x))]: ...


@spec(small=Invariant(lambda s: s.x <= 3))
@dataclass
class Renamed:
    x: State[int] = 0

    def step(self) -> Annotated[None, Requires(lambda s: s.x < 3), Action()]:
        self.x = up(self.x)


@spec()
@dataclass
class Refused:
    items: State[tuple[tuple[int, ...], ...]] = ()

    def put(self, x: int) -> Annotated[None, Requires(lambda s, x: len(s.items) < 2), Action(lambda s, x: prime(s.items) == ordered((*s.items, (x, 0))))]: ...


imported = Model(Imported, check_deadlock=False)
renamed = Model(Renamed, check_deadlock=False)
refused = Model(Refused, domains={int: range(0, 2)}, check_deadlock=False)

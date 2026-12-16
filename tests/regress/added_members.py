"""A member added by `add`, `update`, `append` or `extend` not of the
list's or set's type: a state variable's is refused as a value not of its
declared type, as an item assigned by subscript is; a local's type grows
by it, so `sorted` of ints and None is refused as an order of values not
ints. Python fails only where the values are ordered (`None < 1`), TLA⁺
on `<` of None. tanny gave the local ERROR internal (fuzz seed 20261221,
a mutant of the suite's stdlib.py), its type staying a set of ints; and
the state PASS, where a type checker refuses the append.

Expected:
    local: ERROR unsupported
    state: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Invariant, Model, Pure, State, spec


def reach(start: int) -> Pure[tuple[int, ...]]:
    seen = {start}
    seen.add(None)
    return tuple(sorted(seen))


@spec(ok=Invariant(lambda s: 1 in reach(s.n)))
@dataclass
class Local:
    n: State[int] = 1

    def go(self) -> Annotated[None, Action()]:
        self.n = 1


@spec(init=Init(lambda s: s.xs == []))
@dataclass
class Stored:
    xs: State[list[int]]

    def go(self) -> Annotated[None, Action()]:
        if len(self.xs) >= 2:
            raise ValueError()
        self.xs.append(None)


local = Model(Local)
state = Model(Stored, check_deadlock=False)

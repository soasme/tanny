"""What a body's loops, calls and failures mean.

Expected:
    endless: FAIL runtime go
    set_order: ERROR unsupported
    sorted_order: PASS
    raised_late: ERROR unsupported
    clear_arity: ERROR unsupported
    stuttering: PASS
    updated: PASS
    updated_by_pairs: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, ActionInvariant, Init, Invariant, Model, State, prime, spec


@spec(small=Invariant(lambda s: s.n < 5))
@dataclass
class Endless:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        while True:  # reported: a checker must bound or detect it (checker.md §4.3)
            pass


@spec(init=Init(lambda s: s.order == []), first=Invariant(lambda s: s.order == [] or s.order[0] == 1))
@dataclass
class SetOrder:
    order: State[list[int]]

    def go(self) -> Annotated[None, Action()]:
        xs = []
        for x in {3, 1, 2}:  # an order Python's hashes give, not TLA+'s
            xs.append(x)
        self.order = xs


@spec(init=Init(lambda s: s.order == []), first=Invariant(lambda s: s.order == [] or s.order[0] == 1))
@dataclass
class SortedOrder:
    order: State[list[int]]

    def go(self) -> Annotated[None, Action()]:
        xs = []
        for x in sorted({3, 1, 2}):
            xs.append(x)
        self.order = xs


@spec(small=Invariant(lambda s: s.n < 5))
@dataclass
class RaisedLate:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n += 1
        if self.n > 3:
            raise ValueError(self.n)  # after a write: the state has changed


@spec(init=Init(lambda s: s.items == []), small=Invariant(lambda s: len(s.items) < 5))
@dataclass
class ClearArity:
    items: State[list[int]]

    def go(self) -> Annotated[None, Action()]:
        self.items.clear(1)


# a step that changes nothing is no step of the action invariant's
@spec(grows=ActionInvariant(lambda s: prime(s.n) > s.n))
@dataclass
class Stuttering:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        if self.n < 2:
            self.n += 1



# set.update takes any collection; Python's dict.update takes pairs too
@spec(init=Init(lambda s: s.xs == set()), all_in=Invariant(lambda s: s.xs <= {1, 2, 3}))
@dataclass
class Updated:
    xs: State[set[int]]

    def go(self) -> Annotated[None, Action()]:
        self.xs.update((1, 2))
        self.xs.update([3])


@spec(init=Init(lambda s: s.d == {}))
@dataclass
class UpdatedByPairs:
    d: State[dict[int, int]]

    def go(self) -> Annotated[None, Action()]:
        self.d.update([(1, 2)])

endless = Model(Endless, check_deadlock=False)
set_order = Model(SetOrder, check_deadlock=False)
sorted_order = Model(SortedOrder, check_deadlock=False)
raised_late = Model(RaisedLate, check_deadlock=False)
clear_arity = Model(ClearArity, check_deadlock=False)
stuttering = Model(Stuttering, check_deadlock=False)
updated = Model(Updated, check_deadlock=False)
updated_by_pairs = Model(UpdatedByPairs, check_deadlock=False)

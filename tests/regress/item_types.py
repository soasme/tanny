"""A value stored at a key or index, of another type than the variable's
items: Python fails only where the item is used, Manyan wherever it is,
and Tanny gave ERROR internal. A local's items take the type of what is
stored, checked where the local is stored. Found by make fuzz's crash run,
a mutant of inner[2] = 1 - inner[2].

Expected:
    state_dict_item: ERROR unsupported
    state_list_item: ERROR unsupported
    local_dict_item: ERROR unsupported
    items_of_their_type: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Invariant, Model, State, spec


@spec(init=Init(lambda s: s.nested == {1: {1: 0}}), ok=Invariant(lambda s: s.nested[1][1] in (0, 1)))
@dataclass
class StateDictItem:
    nested: State[dict[int, dict[int, int]]]

    def flip(self) -> Annotated[None, Action()]:
        inner = self.nested[1].copy()
        inner = 1 - inner[1]
        self.nested[1] = inner


@spec(init=Init(lambda s: s.xs == [0]), ok=Invariant(lambda s: s.xs[0] < 3))
@dataclass
class StateListItem:
    xs: State[list[int]]

    def pair(self) -> Annotated[None, Action()]:
        self.xs[0] = (self.xs[0], self.xs[0])


@spec(init=Init(lambda s: s.nested == {1: {1: 0}}), ok=Invariant(lambda s: s.nested[1][1] in (0, 1)))
@dataclass
class LocalDictItem:
    nested: State[dict[int, dict[int, int]]]

    def flatten(self) -> Annotated[None, Action()]:
        d = dict(self.nested)
        d[1] = 1
        self.nested = d


@spec(init=Init(lambda s: s.nested == {1: {1: 0}} and s.xs == [0]), ok=Invariant(lambda s: s.nested[1][1] in (0, 1) and s.xs[0] < 3))
@dataclass
class ItemsOfTheirType:
    nested: State[dict[int, dict[int, int]]]
    xs: State[list[int]]

    def step(self) -> Annotated[None, Action()]:
        inner = dict(self.nested[1])
        inner[1] = 1 - inner[1]
        self.nested[1] = inner
        self.xs[0] = (self.xs[0] + 1) % 3


state_dict_item = Model(StateDictItem)
state_list_item = Model(StateListItem)
local_dict_item = Model(LocalDictItem)
items_of_their_type = Model(ItemsOfTheirType)

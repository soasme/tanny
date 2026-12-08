"""A list looked up in a set or dict: Python raises TypeError, as it does
not hash a list, even where the set is empty; TLA⁺ answers FALSE.

Expected:
    empty_set_key: ERROR unsupported
    empty_dict_key: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(no_list=Invariant(lambda s: [s.n] not in frozenset()))
@dataclass
class EmptySetKey:
    n: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        self.n = self.n


@spec(no_list=Invariant(lambda s: [s.n] not in {}))
@dataclass
class EmptyDictKey:
    n: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        self.n = self.n


empty_set_key = Model(EmptySetKey, check_deadlock=False)
empty_dict_key = Model(EmptyDictKey, check_deadlock=False)

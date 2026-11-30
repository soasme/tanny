"""A model as temporal-typing's front-end reads it: the class it names is a
specification whether or not it declares one, and a domain is keyed by a type.

Expected:
    plain: ERROR no-actions
    keyed: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, State, spec


@dataclass
class Plain:  # nothing of temporal_typing: still read, with no action
    n: int = 0


@spec()
@dataclass
class Counter:
    n: State[int] = 0

    def add(self, k: int) -> Annotated[None, Action()]:
        self.n = k


plain = Model(Plain)
keyed = Model(Counter, domains={int: [0, 1], len: [0]}, check_deadlock=False)

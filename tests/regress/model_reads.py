"""A model as temporal-typing's front-end reads it: the class it names is a
specification whether or not it declares one, and a domain is keyed by a type.
A body is no body only when it is `...`; a field's role is subscripted once.

Expected:
    plain: ERROR no-actions
    keyed: ERROR unsupported
    two_ellipses: ERROR unsupported
    subscripted_twice: ERROR unknown-name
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


@spec()
@dataclass
class TwoEllipses:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action(lambda s: s.n == 0)]:
        ...
        ...  # a value computed and thrown away: a body, not a stub


@spec()
@dataclass
class SubscriptedTwice:
    n: State[int][int] = 0

    def go(self) -> Annotated[None, Action()]:
        pass


two_ellipses = Model(TwoEllipses, check_deadlock=False)
subscripted_twice = Model(SubscriptedTwice, check_deadlock=False)

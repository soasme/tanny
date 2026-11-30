"""What a class has from its bases and its own declarations, as
temporal-typing's front-end reads them: a stub override over a base's body
is a body, Python's, that does nothing, not no transition; a role
said twice is said once; an async method is no action; and a clause with
no state crashed tanny.

Expected:
    stubbed: ERROR unsupported
    twice: PASS
    asynchronous: ERROR unsupported
    stateless_init: ERROR bad-binding
"""

from dataclasses import dataclass
from typing import Annotated, Protocol

from temporal_typing import Action, Init, Invariant, Model, Requires, State, spec

class Counting(Protocol):
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        assert self.n < 0  # never run: the override's ... is
        self.n = (self.n + 1) % 3


@spec(small=Invariant(lambda s: s.n < 2))
@dataclass
class Stubbed(Counting):
    def go(self) -> Annotated[None, Requires(lambda s: s.n < 1)]: ...  # a body: ..., computed and thrown away


@spec(small=Invariant(lambda s: s.n < 2))
@dataclass
class Twice:
    n: State[State[int]] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 1 - self.n


@spec()
@dataclass
class Asynchronous:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0

    async def later(self) -> Annotated[None, Action()]:
        self.n = 1


@spec(start=Init(lambda: True))
@dataclass
class StatelessInit:
    n: State[int]

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


stubbed = Model(Stubbed, check_deadlock=False)
twice = Model(Twice, check_deadlock=False)
asynchronous = Model(Asynchronous, check_deadlock=False)
stateless_init = Model(StatelessInit, check_deadlock=False)

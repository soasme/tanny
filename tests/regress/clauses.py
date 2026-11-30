"""Clauses as temporal-typing's front-end reads them: a predicate is a lambda
or a module-level function, a description a string literal, Modifies an
action's, and a clause's name not one a base gives.

Expected:
    no_action: ERROR misplaced-clause
    described: ERROR bad-clause
    called: ERROR bad-clause
    inherited: ERROR duplicate-clause
    metadata: ERROR misplaced-clause
    undecorated: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, Modifies, Requires, State, spec

WHY = "small"


@spec()
@dataclass
class NoAction:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0

    def set(self) -> Annotated[None, Modifies("n")]:  # a plain method: Modifies is an action's
        pass


@spec(small=Invariant(lambda s: s.n < 2, WHY))
@dataclass
class Described:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec()
@dataclass
class Called:
    n: State[int] = 0

    def go(self) -> Annotated[None, Requires(len("x") > 0), Action()]:  # a value, not a predicate
        self.n = 0


@spec(small=Invariant(lambda s: s.n < 2))
@dataclass
class Base:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(small=Invariant(lambda s: s.n < 3))
@dataclass
class Inherited(Base):
    pass


@spec()
@dataclass
class Metadata:
    n: State[int] = 0

    def go(self) -> Annotated[None, Requires(len("x")), State(lambda s: True)]:  # no metadata a type takes
        pass


@dataclass
class Undecorated:  # no @spec, yet its fields are State: a specification
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


no_action = Model(NoAction, check_deadlock=False)
described = Model(Described, check_deadlock=False)
called = Model(Called, check_deadlock=False)
inherited = Model(Inherited, check_deadlock=False)
metadata = Model(Metadata, check_deadlock=False)
undecorated = Model(Undecorated, check_deadlock=False)

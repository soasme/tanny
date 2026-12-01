"""What a declaration gives, where no file of the suite reaches it: a model
value written in a body, a variable's `Where`, an optional model value's
truth, and set.remove. Found unrun by make coverage.

Expected:
    named: PASS
    bounded: FAIL invariant n
    held: PASS
    removed: FAIL runtime drop
"""

from dataclasses import dataclass, field
from typing import Annotated

from temporal_typing import Action, Invariant, Model, ModelValue, State, Where, spec


class Proc(ModelValue):
    pass


PROCS = frozenset({Proc("p1"), Proc("p2")})
Small = Annotated[int, Where(lambda x: x < 2, "small")]


@spec(first=Invariant(lambda s: s.owner is None or s.owner == Proc("p1")))
@dataclass
class Named:
    owner: State[Proc | None] = None

    def take(self) -> Annotated[None, Action()]:
        self.owner = Proc("p1")


@spec()
@dataclass
class Bounded:
    n: State[Small] = 0

    def inc(self) -> Annotated[None, Action()]:
        if self.n < 3:
            self.n += 1


# a model value is true, None false
@spec(truth=Invariant(lambda s: (True if s.owner else False) == (s.owner is not None)))
@dataclass
class Held:
    owner: State[Proc | None] = None

    def flip(self, p: Proc) -> Annotated[None, Action()]:
        self.owner = None if self.owner else p


@spec()
@dataclass
class Removed:
    xs: State[set[int]] = field(default_factory=lambda: {1, 2})

    def drop(self) -> Annotated[None, Action()]:
        self.xs.remove(1)  # the second time, a KeyError


named = Model(Named)
bounded = Model(Bounded, check_deadlock=False)
held = Model(Held, domains={Proc: PROCS})
removed = Model(Removed, check_deadlock=False)

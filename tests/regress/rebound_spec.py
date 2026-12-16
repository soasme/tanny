"""The name spec bound again below the classes it decorates, as a model.
temporal-typing's front-end reads a module's name as its last binding, so
@spec here is no specification's, and a subclass that declares nothing of
its own was read only when a model named it, after the specifications were
gathered: tanny panicked (fuzz seed 20261207). Now it is read as the
front-end reads it; and as the front-end of Temporal Typing 0.13.0 does,
a decorator that is no library name, as @spec is not here, is refused.

Expected:
    holds: ERROR unsupported
    spec: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(inv_base=Invariant(lambda s: s.x >= 0))
@dataclass
class Base:
    x: State[int] = 0

    def inc(self) -> Annotated[None, Action()]:
        if self.x < 2:
            self.x += 1


@spec(inv_sub=Invariant(lambda s: s.x <= 2))
@dataclass
class Holds(Base):
    pass


@spec(inv_sub=Invariant(lambda s: s.x <= 1))
@dataclass
class Breaks(Base):
    pass


holds = Model(Holds, check_deadlock=False)
spec = Model(Breaks, check_deadlock=False)

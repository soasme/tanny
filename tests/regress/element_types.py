"""A value stored whose elements are not of the declared type: tanny's
refusal at the store, not Manyan's error comparing a tuple with an int
(fuzz crash, seed 20261203).

Expected:
    nested: ERROR unsupported
    fitting: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, ActionInvariant, Init, Model, State, prime, spec


@spec(init=Init(lambda s: s.xs == (1, 2)), ok=ActionInvariant(lambda s: prime(s.xs)[0] in (1, 2)))
@dataclass
class Nested:
    xs: State[tuple[int, ...]]

    def swap(self) -> Annotated[None, Action()]:
        self.xs = (self.xs[1], self.xs)


@spec(init=Init(lambda s: s.xs == (1, 2)), ok=ActionInvariant(lambda s: prime(s.xs)[0] in (1, 2)))
@dataclass
class Fitting:
    xs: State[tuple[int, ...]]

    def swap(self) -> Annotated[None, Action()]:
        self.xs = (self.xs[1], self.xs[0])


nested = Model(Nested)
fitting = Model(Fitting)

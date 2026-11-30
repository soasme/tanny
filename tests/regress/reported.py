"""Which error a model is refused with, as temporal-typing's front-end says
it: found by fuzzing against its main.

Expected:
    uncontracted: ERROR bad-model
    twice: ERROR duplicate-clause
    selfless: ERROR unsupported
    no_value: ERROR unsupported
    old_style: ERROR misplaced-clause
    no_metadata: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Model, State, spec


def double(n: int) -> int:  # no Requires or Ensures: nothing to check
    return 2 * n


@spec()
@dataclass
class Twice:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action(lambda s: s.n == 0), Action(1)]:  # the second is not read
        self.n = 0


@spec()
@dataclass
class Selfless:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0

    def tick() -> Annotated[None, Action(1)]:  # an action takes self, first
        pass


@spec()
@dataclass
class NoValue:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action(lambda s: s.n + Model == 0)]:  # Model is called, not added
        self.n = 0


@spec()
@dataclass
class OldStyle:
    n: State[int] = 0
    start: Annotated[object, Init(lambda s: s.n == 0)] = None  # as 0.2.0 had it

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


Small = Annotated[int, State(lambda n: 0 <= n < 3)]  # State is no metadata


@spec()
@dataclass
class NoMetadata:
    n: State[Small] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


uncontracted = Model(double, domains={int: range(3)})
twice = Model(Twice, check_deadlock=False)
selfless = Model(Selfless, check_deadlock=False)
no_value = Model(NoValue, check_deadlock=False)
old_style = Model(OldStyle, check_deadlock=False)
no_metadata = Model(NoMetadata, check_deadlock=False)

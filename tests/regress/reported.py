"""Which error a model is refused with, as temporal-typing's front-end says
it: found by fuzzing against its main.

Expected:
    uncontracted: ERROR bad-model
    twice: ERROR duplicate-clause
    selfless: ERROR unsupported
    no_value: ERROR unsupported
    old_style: ERROR misplaced-clause
    no_metadata: ERROR unsupported
    identical: ERROR unsupported
    action_value: ERROR unsupported
    contracted: ERROR misplaced-clause
    respecified: ERROR duplicate-clause
    bare: ERROR bad-clause
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Ensures, Init, Model, Requires, State, spec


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


@spec()
@dataclass
class Identical:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        if self.n is not 1:  # noqa: F632  is compares with None, True or False only
            self.n = 1


@spec()
@dataclass
class ActionValue:
    n: State[int] = 0

    def inc(self) -> Annotated[None, Action()]:
        self.n = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = self.inc // 2  # an action is no value


def halve(n: int) -> Annotated[int, Requires(lambda n: n % 2 == 0), Action(lambda n, result: result * 2 == n)]:
    return n // 2  # Action is no function's clause


@spec(init=Init(lambda s: s.n == 0))
@spec(init=Init())  # the lower one first, then replaced
@dataclass
class Respecified:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(init=Init(lambda s: s.n == 0))
@spec  # bare, so not applied: no duplicate
@dataclass
class Bare:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


uncontracted = Model(double, domains={int: range(3)})
twice = Model(Twice, check_deadlock=False)
selfless = Model(Selfless, check_deadlock=False)
no_value = Model(NoValue, check_deadlock=False)
old_style = Model(OldStyle, check_deadlock=False)
no_metadata = Model(NoMetadata, check_deadlock=False)
identical = Model(Identical, check_deadlock=False)
action_value = Model(ActionValue, check_deadlock=False)
contracted = Model(halve, domains={int: range(3)})
respecified = Model(Respecified, check_deadlock=False)
bare = Model(Bare, check_deadlock=False)

"""Fairness of an action that calls a function by its contract: refused. Fairness
forces a step that changes state, so it would force the value of the call that
does, which the function need never return: `eventually(done)` passed where the
function never gives True. Without fairness the call is read as before.

Expected:
    weak: ERROR unsupported
    strong: ERROR unsupported
    named: ERROR unsupported
    unfair: FAIL property done_once
    no_call: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import (
    Action,
    Ensures,
    Fairness,
    Model,
    Opaque,
    Property,
    State,
    eventually,
    spec,
    strong_fairness,
    weak_fairness,
)


def ready() -> Annotated[bool, Opaque()]:
    return False


def named_ready() -> Annotated[bool, Ensures(lambda result: result in (False, True))]:
    return False


@spec(done_once=Property(lambda s: eventually(s.done)), fair=Fairness(lambda s: weak_fairness(s.finish())))
@dataclass
class Weak:
    done: State[bool] = False

    def finish(self) -> Annotated[None, Action()]:
        if ready():
            self.done = True


@spec(done_once=Property(lambda s: eventually(s.done)), fair=Fairness(lambda s: strong_fairness(s.finish())))
@dataclass
class Strong:
    done: State[bool] = False

    def finish(self) -> Annotated[None, Action()]:
        if ready():
            self.done = True


@spec(done_once=Property(lambda s: eventually(s.done)), fair=Fairness(lambda s: weak_fairness(s.finish())))
@dataclass
class Named:
    done: State[bool] = False

    def finish(self) -> Annotated[None, Action()]:
        if named_ready():
            self.done = True


@spec(done_once=Property(lambda s: eventually(s.done)))
@dataclass
class Unfair:
    done: State[bool] = False

    def finish(self) -> Annotated[None, Action()]:
        if ready():
            self.done = True


@spec(done_once=Property(lambda s: eventually(s.done)), fair=Fairness(lambda s: weak_fairness(s.finish())))
@dataclass
class NoCall:
    done: State[bool] = False

    def finish(self) -> Annotated[None, Action()]:
        self.done = True


weak = Model(Weak, check_deadlock=False)
strong = Model(Strong, check_deadlock=False)
named = Model(Named, check_deadlock=False, by_contract=[named_ready])
unfair = Model(Unfair, check_deadlock=False)
no_call = Model(NoCall, check_deadlock=False)

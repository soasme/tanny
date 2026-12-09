"""A Cover is a state the model must reach, decided once the search is
complete with no other failure; a state a constraint excludes does not count.

Expected:
    reached: PASS
    constrained_away: FAIL cover full
    stepped_away: FAIL cover full
    failure_first: FAIL invariant small
    first_declared: FAIL cover full
    raising: FAIL runtime
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Constant, Cover, Invariant, Model, Requires, State, prime, spec


@spec(full=Cover(lambda s: s.n == s.cap), small=Invariant(lambda s: s.n <= 3))
@dataclass
class Tank:
    cap: Constant[int]
    n: State[int] = 0

    def fill(self) -> Annotated[None, Action(), Requires(lambda s: s.n < s.cap)]:
        self.n += 1


@spec(full=Cover(lambda s: s.n == 3), empty=Cover(lambda s: s.n == 9))
@dataclass
class Two:
    n: State[int] = 0

    def fill(self) -> Annotated[None, Action(), Requires(lambda s: s.n < 2)]:
        self.n += 1


@spec(high=Cover(lambda s: 10 // (s.n - 2) > 100))
@dataclass
class Raising:
    n: State[int] = 0

    def fill(self) -> Annotated[None, Action(), Requires(lambda s: s.n < 3)]:
        self.n += 1


reached = Model(Tank, constants={"cap": 3}, check_deadlock=False)
constrained_away = Model(Tank, constants={"cap": 3}, check_deadlock=False, state_constraint=lambda s: s.n < 3)
stepped_away = Model(Tank, constants={"cap": 3}, check_deadlock=False, action_constraint=lambda s: prime(s.n) < 3)
failure_first = Model(Tank, constants={"cap": 5}, check_deadlock=False)
first_declared = Model(Two, check_deadlock=False)
raising = Model(Raising, check_deadlock=False)

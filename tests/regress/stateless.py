"""A specification with no state variable: Python has one state, the empty one.

Expected:
    counted: PASS
    asserting: FAIL assertion check
    refined: PASS
"""

from dataclasses import dataclass
from typing import Annotated
from temporal_typing import Action, Model, Refines, State, spec

@spec()
@dataclass
class Counted:
    def inc(self) -> Annotated[None, Action()]:
        pass

counted = Model(Counted)

@spec()
@dataclass
class Asserting:
    def check(self) -> Annotated[None, Action()]:
        assert 1 > 2

asserting = Model(Asserting)


@spec()
@dataclass
class Counter:
    n: State[int] = 0

    def inc(self) -> Annotated[None, Action()]:
        if self.n < 2:
            self.n += 1

    def refines_counted(self) -> Refines[Counted]:
        return Refines()


refined = Model(Counter, check_deadlock=False)

"""Each clause's level (semantics.md §2), temporal_typing's operators by
the names a module binds them to, and its calls' arguments by name.

Expected:
    primed_invariant: ERROR level-error
    unchanged_contract: ERROR level-error
    aliased: PASS
    unpacked: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, ActionInvariant, Ensures, Invariant, Model, State, spec
from temporal_typing import prime as after


@spec(next=Invariant(lambda s: after(s.n) == s.n))
@dataclass
class PrimedInvariant:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


# a contract has no state: nothing to keep unchanged
def same(x: int) -> Annotated[int, Ensures(lambda x, result: result == x and after(x) == x)]:
    return x


@spec(up=ActionInvariant(lambda s: after(s.n) == (s.n + 1) % 3))
@dataclass
class Aliased:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action(lambda s: after(s.n) == (s.n + 1) % 3)]:
        self.n = (self.n + 1) % 3


primed_invariant = Model(PrimedInvariant, check_deadlock=False)
unchanged_contract = Model(same, domains={int: range(0, 2)})
aliased = Model(Aliased, check_deadlock=False)
unpacked = Model(Aliased, **{"check_deadlock": False})  # ** names nothing a reader sees

"""Each clause's level (semantics.md §2), temporal_typing's operators by
the names a module binds them to, and its calls' arguments by name.

Expected:
    primed_invariant: ERROR level-error
    unchanged_contract: ERROR level-error
    aliased: PASS
    unpacked: ERROR unsupported
    unchanged_in_unchanged: ERROR level-error
    unchanged_in_prime: ERROR level-error
    prime_in_prime: ERROR level-error
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, ActionInvariant, Ensures, Invariant, Model, State, spec, unchanged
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


# unchanged and prime take a state expression: one of them inside the other
# is a step where a state is wanted, which TLA+ refuses (a fuzz mutant, where
# Tanny gave ERROR internal)
@spec()
@dataclass
class UnchangedInUnchanged:
    n: State[int] = 0

    def stay(self) -> Annotated[None, Action(lambda s: unchanged(s.n, unchanged(s.n)))]: ...


@spec()
@dataclass
class UnchangedInPrime:
    n: State[int] = 0

    def stay(self) -> Annotated[None, Action(lambda s: after(unchanged(s.n)))]: ...


@spec()
@dataclass
class PrimeInPrime:
    n: State[int] = 0

    def stay(self) -> Annotated[None, Action(lambda s: after(after(s.n)) == 0)]: ...


unchanged_in_unchanged = Model(UnchangedInUnchanged, check_deadlock=False)
unchanged_in_prime = Model(UnchangedInPrime, check_deadlock=False)
prime_in_prime = Model(PrimeInPrime, check_deadlock=False)

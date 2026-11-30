"""Reading as Python and temporal-typing's front-end read: a predicate by
its function, an override's clauses with its base's, an alias of a role, a
quoted annotation, a model by replace(...), and an order only of ints.

Expected:
    by_function: PASS
    requires_by_function: PASS
    long_function: ERROR unsupported
    overridden: PASS
    aliased_role: PASS
    quoted: PASS
    narrowed: FAIL invariant tiny
    sorted_in_place: PASS
    sorted_strs: ERROR unsupported
"""

from dataclasses import dataclass, field, replace
from typing import Annotated, Protocol

from temporal_typing import Action, Invariant, Model, Requires, State, prime, spec


def small(s: "Counter") -> bool:
    """At most two."""
    return s.n <= 2


def below_two(s: "Counter") -> bool:
    return s.n < 2


def long(s: "Counter") -> bool:
    x = s.n
    return x >= 0


Count = State[int]


@spec(small=Invariant(small))
@dataclass
class Counter:
    n: State[int] = 0

    def inc(self) -> Annotated[None, Requires(below_two), Action()]:  # dropped, inc would pass 2
        self.n += 1


@spec(positive=Invariant(long))
@dataclass
class Long:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


class Base(Protocol):  # no @spec: its declarations are read, as a base's
    n: State[int] = 0

    def inc(self) -> Annotated[None, Requires(lambda s: s.n < 5), Action(lambda s: prime(s.n) == s.n + 1)]: ...


# both Requires hold: the base's is kept, not replaced
@spec(small=Invariant(lambda s: s.n <= 2), tiny=Invariant(lambda s: s.n <= 1))
@dataclass
class Overridden(Base):
    def inc(self) -> Annotated[None, Requires(lambda s: s.n < 2)]: ...


@spec(small=Invariant(lambda s: s.m <= 3))
@dataclass
class AliasedRole:
    m: Count = 0

    def go(self) -> Annotated[None, Requires(lambda s: s.m < 3), Action()]:
        self.m += 1


@spec(small=Invariant(lambda s: s.n <= 1))
@dataclass
class Quoted:
    n: "State[int]" = 0

    def go(self) -> "Annotated[None, Requires(lambda s: s.n < 1), Action()]":
        self.n += 1


@spec(ordered=Invariant(lambda s: s.xs == [1, 2] or s.xs == [2, 1]))
@dataclass
class Sorting:
    xs: State[list[int]] = field(default_factory=lambda: [2, 1])

    def go(self) -> Annotated[None, Action()]:
        self.xs.sort()
        self.xs.reverse()


@spec(first=Invariant(lambda s: sorted(s.names)[0] == "a"))
@dataclass
class SortedStrs:
    names: State[frozenset[str]] = frozenset({"b", "a"})

    def go(self) -> Annotated[None, Action()]:
        self.names = frozenset({"b", "a"})


by_function = Model(Counter, check_deadlock=False)
requires_by_function = Model(Counter, invariants=["small"], check_deadlock=False)
long_function = Model(Long, check_deadlock=False)
overridden = Model(Overridden, invariants=["small"], check_deadlock=False)
aliased_role = Model(AliasedRole, check_deadlock=False)
quoted = Model(Quoted, check_deadlock=False)
loose = Model(Overridden, invariants=[], check_deadlock=False)
narrowed = replace(loose, invariants=["tiny"])  # replace's keywords over the model's
sorted_in_place = Model(Sorting, check_deadlock=False)
sorted_strs = Model(SortedStrs, check_deadlock=False)

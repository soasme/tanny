"""What belongs in a predicate stays there; a temporal operand is tested
for truth, as Python tests it.

Expected:
    kept: ERROR unsupported
    truthy: PASS
    quantified: PASS
    no_bool: ERROR unsupported
    either_truth: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, Property, State, eventually, spec, unchanged


@spec()
@dataclass
class Kept:
    n: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        kept = unchanged(self.n)
        self.n += kept


@spec(soon=Property(lambda s: eventually(1)))
@dataclass
class Truthy:
    n: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        self.n = self.n


# all and any test each item for truth: 0 is false
@spec(truth=Invariant(lambda s: any((1, s.n)) and not all((1, s.n)) and all([(0,), (1,)]) and not any(frozenset())))
@dataclass
class Quantified:
    n: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        self.n = self.n


# a tuple's truth and a set's, in one list: TLA+ tests neither
@spec(truth=Invariant(lambda s: all([(0,), {1}])))
@dataclass
class EitherTruth:
    n: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        self.n = self.n


# bool() is not among checker.md §4.2's builtins
@spec(truth=Invariant(lambda s: bool(s.n) or s.n == 0))
@dataclass
class NoBool:
    n: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        self.n = self.n


kept = Model(Kept, check_deadlock=False)
truthy = Model(Truthy, check_deadlock=False)
quantified = Model(Quantified, check_deadlock=False)
no_bool = Model(NoBool, check_deadlock=False)
either_truth = Model(EitherTruth, check_deadlock=False)

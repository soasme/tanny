"""A module's constants, with the value Python gives them, or refused.

Expected:
    last_key: PASS
    first_key: FAIL invariant first
    true_is_one: ERROR unsupported
    rebound: PASS
    augmented: ERROR unsupported
    annotated: PASS
    past_tla: ERROR unsupported
    past_i64: ERROR unsupported
    bool_or_int: ERROR unsupported
    bool_in_ints: ERROR unsupported
    negative: PASS
    bool_key: ERROR unsupported
    listed: PASS
    hashed: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec

KEYS = {1: 2, 1: 3}  # Python keeps a key's last value
TRUE_IS_ONE = {1, True}  # one member in Python, two in TLA+
TWICE = 1
TWICE = 2
AUGMENTED = 1
AUGMENTED += 1
ANNOTATED: int = 3
PAST_TLA = 2147483648
PAST_I64 = range(9223372036854775800, 9223372036854775807, 3)
MIXED = (0, False)
NEGATIVE = -2
BOOL_KEY = {-2: 1, True: 0}  # TLA+ cannot compare -2 with TRUE to build it
LISTED = list(range(3))
HASHED = list(frozenset({10, 9, 3}))  # [9, 10, 3] in CPython: its hashes' order


@spec(last=Invariant(lambda s: KEYS[1] == 3 and len(KEYS) == 1))
@dataclass
class LastKey:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(first=Invariant(lambda s: KEYS[1] == 2))
@dataclass
class FirstKey:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(one=Invariant(lambda s: len(TRUE_IS_ONE) == 1))
@dataclass
class TrueIsOne:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(last=Invariant(lambda s: TWICE == 2))
@dataclass
class Rebound:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(two=Invariant(lambda s: AUGMENTED == 2))
@dataclass
class Augmented:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(three=Invariant(lambda s: ANNOTATED == 3))
@dataclass
class Annotated_:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(big=Invariant(lambda s: PAST_TLA > 0))
@dataclass
class PastTla:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(three=Invariant(lambda s: len(PAST_I64) == 3))
@dataclass
class PastI64:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


# Python holds True == 1; TLA+ cannot compare them
@spec(equal=Invariant(lambda s: s.n == 1))
@dataclass
class BoolOrInt:
    n: State[int | bool] = True

    def go(self) -> Annotated[None, Action()]:
        self.n = 1


@spec(found=Invariant(lambda s: 0 in MIXED[1:]))
@dataclass
class BoolInInts:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


# a negative constant in place: x * (-2), -(-2)
@spec(signs=Invariant(lambda s: s.n * NEGATIVE == 0 and -NEGATIVE == 2 and NEGATIVE - NEGATIVE == 0))
@dataclass
class Negative:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(two=Invariant(lambda s: len(BOOL_KEY) == 2))
@dataclass
class BoolKey:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(listed=Invariant(lambda s: LISTED == [0, 1, 2]))
@dataclass
class Listed:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec(first=Invariant(lambda s: HASHED[0] == 9))
@dataclass
class Hashed:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


last_key = Model(LastKey, check_deadlock=False)
first_key = Model(FirstKey, check_deadlock=False)
true_is_one = Model(TrueIsOne, check_deadlock=False)
rebound = Model(Rebound, check_deadlock=False)
augmented = Model(Augmented, check_deadlock=False)
annotated = Model(Annotated_, check_deadlock=False)
past_tla = Model(PastTla, check_deadlock=False)
past_i64 = Model(PastI64, check_deadlock=False)
bool_or_int = Model(BoolOrInt, check_deadlock=False)
bool_in_ints = Model(BoolInInts, check_deadlock=False)
negative = Model(Negative, check_deadlock=False)
bool_key = Model(BoolKey, check_deadlock=False)
listed = Model(Listed, check_deadlock=False)
hashed = Model(Hashed, check_deadlock=False)

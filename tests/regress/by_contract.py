"""A call taken by its contract: each contract by_contract names is checked
first, then each call in an action's body is any value of the result's
domain the postconditions and the return type's Where allow; an Opaque
function's contract is trusted, never checked.

Expected:
    as_written: PASS
    by_contract: PASS
    contract_first: FAIL contract wrong
    precondition: FAIL precondition step
    no_value: FAIL contract step
    narrowed: FAIL contract even
    trusted: PASS
    trusted_loose: FAIL invariant bounded
    trusted_precondition: FAIL precondition read
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Ensures, Invariant, Model, Opaque, Requires, State, Where, spec


def step(x: int) -> Annotated[int, Requires(lambda x: x >= 0), Ensures(lambda x, result: x < result <= x + 2)]:
    return x + 1


def wrong(x: int) -> Annotated[int, Ensures(lambda x, result: result > x)]:
    return x


def even(x: int) -> Annotated[int, Where(lambda r: r % 2 == 0), Ensures(lambda x, result: x < result <= x + 2)]:
    return x + 1 + (x + 1) % 2


def read(path: str) -> Annotated[int, Opaque(), Requires(lambda path: path != ""), Ensures(lambda result: 0 <= result <= 2)]:
    with open(path) as f:
        return len(f.read())


def loose() -> Annotated[int, Opaque(), Ensures(lambda result: result >= 0)]:
    return 0


@spec(bounded=Invariant(lambda s: 0 <= s.n <= 6))
@dataclass
class Climb:
    n: State[int] = 0

    def up(self) -> Annotated[None, Action(), Requires(lambda s: s.n < 4)]:
        self.n = step(self.n)


@spec(bounded=Invariant(lambda s: -1 <= s.n <= 6))
@dataclass
class Below:
    n: State[int] = -1

    def up(self) -> Annotated[None, Action(), Requires(lambda s: s.n < 2)]:
        self.n = step(self.n)


@spec()
@dataclass
class Wrong:
    n: State[int] = 0

    def up(self) -> Annotated[None, Action(), Requires(lambda s: s.n < 2)]:
        self.n = wrong(self.n)


@spec()
@dataclass
class Even:
    n: State[int] = 0

    def up(self) -> Annotated[None, Action(), Requires(lambda s: s.n < 3)]:
        self.n = even(self.n)


@spec(bounded=Invariant(lambda s: 0 <= s.n <= 2))
@dataclass
class Reader:
    n: State[int] = 0
    path: State[str] = "a.txt"

    def load(self) -> Annotated[None, Action()]:
        self.n = read(self.path)

    def forget(self) -> Annotated[None, Action()]:
        self.path = ""


@spec(bounded=Invariant(lambda s: 0 <= s.n <= 2))
@dataclass
class Loose:
    n: State[int] = 0

    def load(self) -> Annotated[None, Action()]:
        self.n = loose()


as_written = Model(Climb, check_deadlock=False)
by_contract = Model(Climb, domains={int: range(0, 7)}, check_deadlock=False, by_contract=[step])
contract_first = Model(Wrong, domains={int: range(0, 3)}, check_deadlock=False, by_contract=[wrong])
precondition = Model(Below, domains={int: range(-1, 4)}, check_deadlock=False, by_contract=[step])
no_value = Model(Climb, domains={int: range(0, 3)}, check_deadlock=False, by_contract=[step])
narrowed = Model(Even, domains={int: range(0, 4)}, check_deadlock=False, by_contract=[even])  # from 2, only 4 is even: no value of 0..3
trusted = Model(Reader, domains={int: range(0, 4)}, check_deadlock=False, actions=["load"])
trusted_loose = Model(Loose, domains={int: range(0, 4)}, check_deadlock=False)
trusted_precondition = Model(Reader, domains={int: range(0, 4)}, check_deadlock=False)

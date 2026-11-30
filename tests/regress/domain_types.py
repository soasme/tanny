"""A domain or a constant holds values of its type, element by element: a
str among a domain's ints is a bad-domain, not a str the checker is handed.

Expected:
    domain_holds_str: ERROR bad-domain
    constant_holds_str: ERROR bad-domain
    fine: PASS
"""

from typing import Annotated

from temporal_typing import Constant, Model, Requires, State, Action, spec, Where
from dataclasses import dataclass

Sorted = Annotated[tuple[int, ...], Where(lambda xs: all(xs[i] <= xs[i + 1] for i in range(len(xs) - 1)))]


def first(xs: Sorted) -> Annotated[int, Requires(lambda xs: len(xs) > 0)]:
    return xs[0]


@spec()
@dataclass
class Box:
    limit: Constant[int]
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = self.limit


domain_holds_str = Model(first, domains={Sorted: [(1,), (2, "", 4)]})
constant_holds_str = Model(Box, constants={"limit": "two"}, check_deadlock=False)
fine = Model(first, domains={Sorted: [(1,), (2, 2, 4)]})

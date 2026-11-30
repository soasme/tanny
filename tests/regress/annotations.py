"""What an annotation naming temporal_typing says, read as its front-end
reads it, and constants it computes: found by fuzzing against its main.
A return type that names the library and does not read refuses its method;
tanny took it as a plain one, and the models gave a PASS.

Expected:
    undefined: ERROR unsupported
    action_type: ERROR unsupported
    bare_refines: ERROR unsupported
    two_parameters: ERROR unsupported
    symmetric: PASS
    counted: PASS
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Constant, Ensures, Model, ModelValue, Refines, State, Symmetry, Where, prime, spec


@spec()
@dataclass
class Undefined:
    n: State[int] = 0

    def go(self) -> Box[None, Action()]:  # noqa: F821  Box is not defined
        pass


@spec()
@dataclass
class ActionType:
    n: State[int] = 0

    def go(self) -> Action[None, Action(lambda s: prime(s.n) == 0)]:  # Action is no type
        pass


@spec()
@dataclass
class BareRefines:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0

    def abstract(self) -> Refines:  # Refines[A] only
        return self


Pair = Annotated[int, Where(lambda x, y: x < 3)]  # a Where takes the value only


def double(n: Pair) -> Annotated[int, Ensures(lambda n, result: result == 2 * n)]:
    return 2 * n


class Proc(ModelValue):
    pass


PROCS = Symmetry({Proc("p1"), Proc("p2")})  # a set of model values, named


@spec()
@dataclass
class Symmetric:
    procs: Constant[frozenset[Proc]]
    owner: State[Proc | None] = None

    def take(self, p: Proc) -> Annotated[None, Action()]:
        if self.owner is None and p in self.procs:
            self.owner = p


@spec()
@dataclass
class Counted:
    limit: Constant[int]
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        if self.n < self.limit:
            self.n += 1


undefined = Model(Undefined, check_deadlock=False)
action_type = Model(ActionType, check_deadlock=False)
bare_refines = Model(BareRefines, check_deadlock=False)
two_parameters = Model(double, domains={Pair: range(3)})
symmetric = Model(Symmetric, constants={"procs": PROCS}, domains={Proc: PROCS}, check_deadlock=False)
counted = Model(Counted, constants={"limit": len("ab")}, check_deadlock=False)

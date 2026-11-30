"""What temporal-typing's front-end refuses, tanny checked: a library name
as a field's type, Modifies of what is no variable, a Where with a bad
description, a body of an action the model leaves out, and a return type
that subscripts a subscript.

Expected:
    library_type: ERROR unsupported
    modifies_nothing: ERROR unknown-name
    described_where: ERROR unsupported
    left_out: ERROR unsupported
    subscripted: ERROR unknown-name
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, Modifies, State, Where, spec

Small = Annotated[int, Where(lambda x: 0 <= x < 3, Where(lambda x: x < 3))]  # a description that is no string


@spec()
@dataclass
class LibraryType:
    n: State[int] = 0
    m: Action[int] = 0  # no type

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


@spec()
@dataclass
class ModifiesNothing:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action(), Modifies("n", "m")]:
        self.n = 0


@spec()
@dataclass
class DescribedWhere:
    n: State[Small] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0


class Other:
    n = 0


@spec()
@dataclass
class LeftOut:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0

    def other(self) -> Annotated[None, Action()]:
        Other.n = 1  # not the state's own field


@spec()
@dataclass
class Subscripted:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = 0

    def bump(self) -> Annotated[None, Action()][None, Action()]:
        pass


library_type = Model(LibraryType, check_deadlock=False)
modifies_nothing = Model(ModifiesNothing, check_deadlock=False)
described_where = Model(DescribedWhere, check_deadlock=False)
left_out = Model(LeftOut, actions=["go"], check_deadlock=False)
subscripted = Model(Subscripted, check_deadlock=False)

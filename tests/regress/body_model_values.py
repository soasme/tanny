"""A model value only an action's body names is declared, as one a domain
names is: Tanny 0.10.0 and older declared it in the configuration and not
in the module, and Manyan refused the translation (ERROR internal).

Expected:
    named_in_body: FAIL invariant unowned
    named_in_body_passes: PASS
"""

from dataclasses import dataclass, field
from typing import Annotated

from temporal_typing import Action, Invariant, Model, ModelValue, State, spec


class Proc(ModelValue):
    pass


@spec(unowned=Invariant(lambda s: len(s.owner) == 0))
@dataclass
class Claims:
    owner: State[dict[int, Proc]] = field(default_factory=dict)

    def claim(self, k: int) -> Annotated[None, Action()]:
        self.owner = {**self.owner, k: Proc("p1")}


@spec(owned_by_p1=Invariant(lambda s: all(p == Proc("p1") for p in s.owner.values())))
@dataclass
class Claimed:
    owner: State[dict[int, Proc]] = field(default_factory=dict)

    def claim(self, k: int) -> Annotated[None, Action()]:
        self.owner = {**self.owner, k: Proc("p1")}


named_in_body = Model(Claims, domains={int: range(1, 3)}, check_deadlock=False)
named_in_body_passes = Model(Claimed, domains={int: range(1, 3)}, check_deadlock=False)

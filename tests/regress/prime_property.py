"""A property has no steps: `unchanged` in one translated to a formula Manyan
rejects, an ERROR internal.

Expected:
    model: ERROR level-error
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, Property, State, spec, unchanged


@spec(never=Property(lambda s: unchanged(False)))
@dataclass
class Stay:
    x: State[int] = 1

    def stay(self) -> Annotated[None, Action()]:
        pass


model = Model(Stay)

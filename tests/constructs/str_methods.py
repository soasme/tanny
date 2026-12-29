"""str methods: upper, split, join, startswith.

Expected:
    model: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(ok=Invariant(lambda s: s.word in ('a b', 'c')))
@dataclass
class Probe:
    word: State[str] = 'a b'

    def step(self) -> Annotated[None, Action()]:
        parts = self.word.split(' ')
        if '-'.join(parts).startswith('a') and self.word.upper() == 'A B':
            self.word = 'c'


model = Model(Probe, check_deadlock=False)

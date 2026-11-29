"""A key-value store with a log of the keys last written, by dict and list bodies.

Expected:
    model: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Invariant, Model, State, spec


@spec(
    init=Init(lambda s: s.data == {} and s.log == []),
    logged=Invariant(lambda s: all(k in s.data for k in s.log)),
    short=Invariant(lambda s: len(s.log) <= 3),
)
@dataclass
class Store:
    data: State[dict[int, int]]
    log: State[list[int]]

    def put(self, k: int, v: int) -> Annotated[None, Action()]:
        self.data[k] = v
        log = list(self.log)
        log.append(k)
        if len(log) > 3:
            log = log[1:]
        self.log = log

    def delete(self, k: int) -> Annotated[None, Action()]:
        if k in self.data:
            del self.data[k]
            self.log = [e for e in self.log if e != k]


model = Model(Store, domains={int: range(1, 4)}, check_deadlock=False)

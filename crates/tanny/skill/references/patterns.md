# Temporal Typing Specification Patterns

Copy-ready patterns for common verification tasks. Every example below parses cleanly with `temporal_typing.frontend` and checks with `tanny`.

## 1. Concurrency, `ModelValue`, `Fairness`, and Liveness

```python
from dataclasses import dataclass
from typing import Annotated, Literal

from temporal_typing import (
    Action,
    Constant,
    Fairness,
    Init,
    Invariant,
    Model,
    ModelValue,
    Modifies,
    Property,
    Requires,
    State,
    leads_to,
    spec,
    strong_fairness,
    weak_fairness,
)


class Proc(ModelValue):
    pass


PC = Literal["idle", "wait", "crit"]


@spec(
    init=Init(lambda s: s.pc == {p: "idle" for p in s.procs} and s.holder is None),
    mutual_exclusion=Invariant(
        lambda s: len({p for p in s.procs if s.pc[p] == "crit"}) <= 1
    ),
    liveness=Property(
        lambda s: all(leads_to(s.pc[p] == "wait", s.pc[p] == "crit") for p in s.procs)
    ),
    progress=Fairness(
        lambda s: all(strong_fairness(s.enter(p)) and weak_fairness(s.leave(p)) for p in s.procs)
    ),
)
@dataclass
class Lock:
    procs: Constant[frozenset[Proc]]
    pc: State[dict[Proc, PC]]
    holder: State[Proc | None] = None

    def request(self, p: Proc) -> Annotated[None, Requires(lambda s, p: s.pc[p] == "idle"), Action(), Modifies("pc")]:
        self.pc[p] = "wait"

    def enter(self, p: Proc) -> Annotated[
        None,
        Requires(lambda s, p: s.pc[p] == "wait" and s.holder is None),
        Action(),
        Modifies("pc", "holder"),
    ]:
        self.holder = p
        self.pc[p] = "crit"

    def leave(self, p: Proc) -> Annotated[
        None,
        Requires(lambda s, p: s.pc[p] == "crit" and s.holder == p),
        Action(),
        Modifies("pc", "holder"),
    ]:
        self.holder = None
        self.pc[p] = "idle"


PROCS = frozenset({Proc("p1"), Proc("p2")})
lock_model = Model(Lock, constants={"procs": PROCS}, domains={Proc: PROCS})
```

## 2. Refinement (`Refines[Abstract]`)

```python
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Constant, Invariant, Model, Refines, Requires, State, prime, spec


@spec(non_negative=Invariant(lambda s: s.count >= 0))
@dataclass
class AbstractCounter:
    limit: Constant[int]
    count: State[int] = 0

    def inc(self) -> Annotated[None, Requires(lambda s: s.count < s.limit), Action(lambda s: prime(s.count) == s.count + 1)]:
        self.count += 1


@spec(bounded=Invariant(lambda s: len(s.items) <= s.limit))
@dataclass
class ConcreteLog:
    limit: Constant[int]
    items: State[tuple[int, ...]] = ()

    def append(self, x: int) -> Annotated[None, Requires(lambda s, x: len(s.items) < s.limit), Action()]:
        self.items = (*self.items, x)

    def _refines(self) -> Refines[AbstractCounter]:
        return Refines(limit=self.limit, count=len(self.items))


refinement_model = Model(
    ConcreteLog,
    constants={"limit": 2},
    domains={int: (0, 1)},
    check_deadlock=False,
)
```

## 3. Function Contracts (`Requires`, `Ensures`)

```python
from typing import Annotated

from temporal_typing import Ensures, Model, Requires


def clamp(
    x: int,
    lo: int,
    hi: int,
) -> Annotated[
    int,
    Requires(lambda x, lo, hi: lo <= hi),
    Ensures(lambda x, lo, hi, result: lo <= result <= hi),
]:
    if x < lo:
        return lo
    if x > hi:
        return hi
    return x


clamp_model = Model(clamp, domains={int: range(-2, 3)})
```

"""An action that tests a primed bool for its truth, as `prime(s.on)` or
`not prime(s.on)`, there or in an `and` or `or`. tanny wrote `v_on'` and
`~(v_on')`, which TLC cannot assign by: ERROR internal (#9). They are
`v_on' = TRUE` and `v_on' = FALSE`.

Expected:
    switch_model: PASS
    stuck_model: FAIL invariant stays_off
"""

from typing import Annotated, Protocol

from temporal_typing import Action, Init, Invariant, Model, State, prime, spec


@spec(init=Init(lambda s: s.on is False and s.n == 0), small=Invariant(lambda s: s.n <= 2))
class Switch(Protocol):
    on: State[bool]
    n: State[int]

    def flip_on(self) -> Annotated[None, Action(lambda s: not s.on and prime(s.on) and prime(s.n) == s.n)]: ...

    def flip_off(self) -> Annotated[None, Action(lambda s: s.on and not prime(s.on) and prime(s.n) == s.n)]: ...

    def either(self) -> Annotated[None, Action(lambda s: (prime(s.on) or not prime(s.on)) and prime(s.n) == 0)]: ...


@spec(init=Init(lambda s: s.on is False), stays_off=Invariant(lambda s: s.on is False))
class Stuck(Protocol):
    on: State[bool]

    def turn_on(self) -> Annotated[None, Action(lambda s: prime(s.on))]: ...


switch_model = Model(Switch)
stuck_model = Model(Stuck)

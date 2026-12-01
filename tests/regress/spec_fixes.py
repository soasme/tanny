"""Shrunk models for bugs found by the manyan tests/spec Python equivalents:
Assume level checking, assumption failure naming, misplaced fairness in
Property, unselected actions in enabled, prime(enabled(...)), prime(s.x) in
tuple, Property(always(False)), choose, multi-for and (k, v) comprehensions,
enumerate, zip, and string concatenation/len.

Expected:
    assume_state_err: ERROR level-error
    assume_pure_err: ERROR level-error
    assume_named_fail: FAIL assumption positive
    fairness_in_prop_err: ERROR misplaced-clause
    enabled_primed_pass: PASS
    enabled_primed_fail: FAIL deadlock
    implies_action_pass: PASS
    prop_box_false_fail: FAIL property never
    choose_pass: PASS
    choose_none_fail: FAIL runtime step
    comprehensions_pass: PASS
    string_concat_fail: FAIL invariant short
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import (
    Action,
    ActionInvariant,
    Assume,
    Constant,
    Init,
    Invariant,
    Model,
    Property,
    Pure,
    State,
    always,
    choose,
    enabled,
    implies,
    prime,
    spec,
    weak_fairness,
)


@spec(bad=Assume(lambda s: s.x >= 0))
@dataclass
class AssumeState:
    x: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        pass


@spec(bad=Assume(lambda s: s.val() > 0))
@dataclass
class AssumePure:
    x: State[int] = 0

    def val(self) -> Pure[int]:
        return 1

    def stay(self) -> Annotated[None, Action()]:
        pass


@spec(positive=Assume(lambda s: s.k > 0))
@dataclass
class AssumeNamed:
    k: Constant[int] = 0
    x: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        pass


@spec(bad=Property(lambda s: weak_fairness(s.stay())))
@dataclass
class FairnessInProp:
    x: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        pass


@spec(
    done_ok=ActionInvariant(lambda s: (not prime(enabled(s.inc()))) == (prime(s.x) == 2)),
)
@dataclass
class EnabledPrimed:
    x: State[int] = 0

    def target(self) -> Annotated[None, Action(lambda s: s.x == 1 and prime(s.x) == 2)]:
        ...

    def inc(self) -> Annotated[None, Action()]:
        if self.x >= 2:
            raise ValueError("done")
        self.x += 1

    def jump(self) -> Annotated[None, Action(lambda s: prime(s.x) == 1 and prime(enabled(s.target())))]:
        ...


@spec()
@dataclass
class EnabledPrimedFail:
    x: State[int] = 0

    def target(self) -> Annotated[None, Action(lambda s: s.x == 0 and prime(s.x) == 0)]:
        ...

    def step(self) -> Annotated[None, Action(lambda s: prime(s.x) == 1 and prime(enabled(s.target())))]:
        ...


@spec(ok=Invariant(lambda s: s.x in (0, 1)))
@dataclass
class ImpliesAction:
    x: State[int] = 0

    def flip(self) -> Annotated[
        None,
        Action(lambda s: prime(s.x) in (0, 1) and implies(s.x == 0, prime(s.x) == 1) and implies(s.x == 1, prime(s.x) == 0)),
    ]:
        ...


@spec(never=Property(lambda s: always(False)))
@dataclass
class PropBoxFalse:
    x: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        pass


@spec(ok=Invariant(lambda s: s.x == choose((1, 2, 3), lambda v: v >= 2)))
@dataclass
class ChooseOk:
    x: State[int] = 2

    def pick(self) -> Annotated[None, Action(lambda s: prime(s.x) == choose((1, 2, 3), lambda v: v >= 2))]:
        ...


@spec()
@dataclass
class ChooseNone:
    x: State[int] = 0

    def step(self) -> Annotated[None, Action(lambda s: prime(s.x) == choose((1, 2), lambda v: v > 5))]:
        ...


@spec(
    init=Init(lambda s: s.d == {"a": 1, "b": 2}),
    ok=Invariant(
        lambda s: ({x + y for x in (1, 2) for y in (10, 20)} == frozenset({11, 12, 21, 22}))
        and ([(a, b) for a in (1, 2) for b in (3, 4)] == [(1, 3), (1, 4), (2, 3), (2, 4)])
        and ({k: v for k, v in s.d.items()} == s.d)
        and (tuple(enumerate((10, 20))) == ((0, 10), (1, 20)))
        and (tuple(zip((1, 2), (10, 20))) == ((1, 10), (2, 20)))
    ),
)
@dataclass
class Comprehensions:
    d: State[dict[str, int]]

    def stay(self) -> Annotated[None, Action()]:
        pass


@spec(short=Invariant(lambda s: len(s.s) < 3))
@dataclass
class StringConcat:
    s: State[str] = "a"

    def grow(self) -> Annotated[None, Action()]:
        self.s = self.s + "b"


assume_state_err = Model(AssumeState)
assume_pure_err = Model(AssumePure)
assume_named_fail = Model(AssumeNamed)
fairness_in_prop_err = Model(FairnessInProp)
enabled_primed_pass = Model(EnabledPrimed, actions=["inc", "jump"], check_deadlock=False)
enabled_primed_fail = Model(EnabledPrimedFail, actions=["step"], check_deadlock=True)
implies_action_pass = Model(ImpliesAction)
prop_box_false_fail = Model(PropBoxFalse)
choose_pass = Model(ChooseOk)
choose_none_fail = Model(ChooseNone)
comprehensions_pass = Model(Comprehensions)
string_concat_fail = Model(StringConcat)

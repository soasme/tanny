"""Invariants checked for induction within the domains (tanny check --inductive).

``x`` is only ever 0 or 2, so ``non_negative`` holds in every reachable
state, but it is not inductive: from 3, a state of the domain where it
holds, ``flip`` steps to -1. ``zero_or_two`` is. A dict's type holds every
dict of its keys and values, so ``a_small`` raises on ``{}``, unless
``has_a``, declared before it, keeps the states it is evaluated in to those
that have the key.

Options: --inductive

Expected:
    inductive: PASS
    not_inductive: FAIL induction non_negative
    initially_false: FAIL invariant positive
    raises: FAIL runtime
    guarded: PASS
    no_domain: ERROR missing-domain
    unbounded: ERROR unsupported
"""

from dataclasses import dataclass, field
from typing import Annotated

from temporal_typing import Action, Invariant, Model, ModelValue, State, spec


@spec(
    non_negative=Invariant(lambda s: s.x >= 0),
    zero_or_two=Invariant(lambda s: s.x in (0, 2)),
    positive=Invariant(lambda s: s.x > 0),
)
@dataclass
class Flip:
    x: State[int] = 0

    def flip(self) -> Annotated[None, Action()]:
        self.x = 2 - self.x


inductive = Model(Flip, invariants=["zero_or_two"], domains={int: range(-1, 4)})
not_inductive = Model(Flip, invariants=["non_negative"], domains={int: range(-1, 4)})
initially_false = Model(Flip, invariants=["positive"], domains={int: range(-1, 4)})
no_domain = Model(Flip, invariants=["zero_or_two"])


class K(ModelValue):
    pass


@spec(
    has_a=Invariant(lambda s: K("a") in s.d),
    a_small=Invariant(lambda s: s.d[K("a")] <= 1),
)
@dataclass
class Bits:
    d: State[dict[K, int]] = field(default_factory=lambda: {K("a"): 0})

    def bump(self, k: K) -> Annotated[None, Action()]:
        if k in self.d:
            self.d[k] = 1 - self.d[k]


raises = Model(Bits, invariants=["a_small"], domains={int: range(0, 3), K: (K("a"), K("b"))})
guarded = Model(Bits, domains={int: range(0, 3), K: (K("a"), K("b"))})


@spec(short=Invariant(lambda s: len(s.xs) < 3))
@dataclass
class Log:
    xs: State[list[int]] = field(default_factory=list)

    def add(self) -> Annotated[None, Action()]:
        if len(self.xs) < 2:
            self.xs.append(0)


unbounded = Model(Log)

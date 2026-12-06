"""An action predicate that primes a variable on one path of a conditional
only: on the other the step does not say what the variable becomes, as
TLA+ reads it. tanny gave ERROR internal, Manyan's "not completely
specified" (#6); it now names the action and the variable. With the
variable kept on the other path, the model checks.

Expected:
    one_branch: ERROR unsupported
    both_branches: PASS
"""

from typing import Annotated, Protocol

from temporal_typing import Action, Init, Invariant, Model, State, prime, spec


@spec(init=Init(lambda s: s.n == 0 and s.done == 0), bounded=Invariant(lambda s: s.done <= 1))
class OneBranch(Protocol):
    n: State[int]
    done: State[int]

    def step(self) -> Annotated[
        None,
        Action(lambda s: (prime(s.n) == s.n + 1 and prime(s.done) == 1) if s.n == 0 else prime(s.n) == s.n + 1),
    ]: ...


@spec(init=Init(lambda s: s.n == 0 and s.done == 0), bounded=Invariant(lambda s: s.done <= 1))
class BothBranches(Protocol):
    n: State[int]
    done: State[int]

    def step(self) -> Annotated[
        None,
        Action(
            lambda s: (prime(s.n) == s.n + 1 and prime(s.done) == 1)
            if s.n == 0
            else (prime(s.n) == s.n + 1 and prime(s.done) == s.done)
        ),
    ]: ...


one_branch = Model(OneBranch, state_constraint=lambda s: s.n <= 3)
both_branches = Model(BothBranches, state_constraint=lambda s: s.n <= 3)

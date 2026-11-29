"""Two-phase commit, from temporal-typing's examples, with seven resource managers.

Expected:
    model: PASS
"""

from __future__ import annotations

from typing import Annotated, Literal, Protocol

from temporal_typing import (
    Action,
    Assume,
    Constant,
    Fairness,
    Init,
    Invariant,
    Model,
    ModelValue,
    Property,
    Requires,
    State,
    Symmetry,
    implies,
    leads_to,
    prime,
    spec,
    weak_fairness,
)

RMState = Literal["working", "prepared", "committed", "aborted"]
TMState = Literal["init", "committed", "aborted"]


class RM(ModelValue):
    """A resource manager."""


@spec(
    non_empty_rms=Assume(lambda s: len(s.rms) > 0),
    init=Init(lambda s: s.rm_state == {r: "working" for r in s.rms} and s.tm_state == "init" and s.tm_prepared == frozenset()),
    consistent=Invariant(
        lambda s: not any(s.rm_state[r1] == "committed" and s.rm_state[r2] == "aborted" for r1 in s.rms for r2 in s.rms)
    ),
    commit_requires_all_prepared=Invariant(
        lambda s: implies(
            s.tm_state == "committed",
            all(s.rm_state[r] in ("prepared", "committed") for r in s.rms),
        )
    ),
    fair=Fairness(
        lambda s: (
            weak_fairness(s.tm_commit())
            and all(weak_fairness(s.rm_rcv_commit(r)) and weak_fairness(s.rm_rcv_abort(r)) for r in s.rms)
        )
    ),
    decision_propagates=Property(
        lambda s: leads_to(
            s.tm_state == "committed",
            all(s.rm_state[r] == "committed" for r in s.rms),
        )
    ),
)
class TwoPhaseCommit(Protocol):
    rms: Constant[frozenset[RM]]
    rm_state: State[dict[RM, RMState]]
    tm_state: State[TMState]
    tm_prepared: State[frozenset[RM]]

    def rm_prepare(
        self, r: RM
    ) -> Annotated[
        None,
        Requires(lambda s, r: s.rm_state[r] == "working"),
        Action(lambda s, r: prime(s.rm_state) == {**s.rm_state, r: "prepared"}),
    ]: ...

    def tm_rcv_prepared(
        self, r: RM
    ) -> Annotated[
        None,
        Requires(lambda s, r: s.tm_state == "init" and s.rm_state[r] == "prepared"),
        Action(lambda s, r: prime(s.tm_prepared) == s.tm_prepared | {r}),
    ]: ...

    def tm_commit(
        self,
    ) -> Annotated[
        None,
        Requires(lambda s: s.tm_state == "init" and s.tm_prepared == s.rms),
        Action(lambda s: prime(s.tm_state) == "committed"),
    ]: ...

    def tm_abort(
        self,
    ) -> Annotated[
        None,
        Requires(lambda s: s.tm_state == "init"),
        Action(lambda s: prime(s.tm_state) == "aborted"),
    ]: ...

    def rm_rcv_commit(
        self, r: RM
    ) -> Annotated[
        None,
        Requires(lambda s, r: s.tm_state == "committed"),
        Action(lambda s, r: prime(s.rm_state) == {**s.rm_state, r: "committed"}),
    ]: ...

    def rm_rcv_abort(
        self, r: RM
    ) -> Annotated[
        None,
        Requires(lambda s, r: s.tm_state == "aborted"),
        Action(lambda s, r: prime(s.rm_state) == {**s.rm_state, r: "aborted"}),
    ]: ...


RMS = frozenset({RM("r1"), RM("r2"), RM("r3"), RM("r4"), RM("r5"), RM("r6"), RM("r7")})

model = Model(TwoPhaseCommit, constants={"rms": RMS}, domains={RM: RMS}, check_deadlock=False)

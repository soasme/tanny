"""List and dict pop (statement and assigned) and list.remove.

Expected:
    pop_stmt_ok: PASS
    pop_stmt_empty: FAIL
    pop_assign_list: PASS
    pop_assign_list_empty: FAIL
    pop_assign_local: PASS
    pop_assign_dict: PASS
    pop_assign_dict_missing: FAIL
    remove_list_dup: PASS
    remove_list_missing: FAIL
"""

from dataclasses import dataclass, field
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(ok=Invariant(lambda s: len(s.xs) <= 1))
@dataclass
class PopStmtOk:
    xs: State[list[int]] = field(default_factory=lambda: [1])

    def step(self) -> Annotated[None, Action()]:
        if self.xs:
            self.xs.pop()
            self.xs.append(1)


@spec()
@dataclass
class PopStmtEmpty:
    xs: State[list[int]] = field(default_factory=lambda: [1])

    def step(self) -> Annotated[None, Action()]:
        self.xs.pop()


@spec(ok=Invariant(lambda s: s.x in (0, 1, 2) and len(s.xs) <= 2 and (s.x == 0 or s.x not in s.xs)))
@dataclass
class PopAssignList:
    xs: State[list[int]] = field(default_factory=lambda: [1, 2])
    x: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        if self.xs:
            self.x = self.xs.pop()


@spec()
@dataclass
class PopAssignListEmpty:
    xs: State[list[int]] = field(default_factory=lambda: [1])
    x: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        self.x = self.xs.pop()


@spec(ok=Invariant(lambda s: s.done in (True, False)))
@dataclass
class PopAssignLocal:
    done: State[bool] = False

    def step(self) -> Annotated[None, Action()]:
        xs = [1, 2]
        x = xs.pop()
        assert x == 2 and xs == [1]
        self.done = True


@spec(ok=Invariant(lambda s: (s.x == 0 and 1 in s.d) or (s.x == 10 and s.d == {})))
@dataclass
class PopAssignDict:
    d: State[dict[int, int]] = field(default_factory=lambda: {1: 10})
    x: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        if 1 in self.d:
            self.x = self.d.pop(1)


@spec()
@dataclass
class PopAssignDictMissing:
    d: State[dict[int, int]] = field(default_factory=lambda: {1: 10})
    x: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        self.x = self.d.pop(1)


@spec(ok=Invariant(lambda s: len(s.xs) != 2 or s.xs == [2, 1]))
@dataclass
class RemoveListDup:
    xs: State[list[int]] = field(default_factory=lambda: [1, 2, 1])

    def step(self) -> Annotated[None, Action()]:
        if 1 in self.xs:
            self.xs.remove(1)


@spec()
@dataclass
class RemoveListMissing:
    xs: State[list[int]] = field(default_factory=lambda: [1])

    def step(self) -> Annotated[None, Action()]:
        self.xs.remove(1)


pop_stmt_ok = Model(PopStmtOk, check_deadlock=False)
pop_stmt_empty = Model(PopStmtEmpty, check_deadlock=False)
pop_assign_list = Model(PopAssignList, check_deadlock=False)
pop_assign_list_empty = Model(PopAssignListEmpty, check_deadlock=False)
pop_assign_local = Model(PopAssignLocal, check_deadlock=False)
pop_assign_dict = Model(PopAssignDict, check_deadlock=False)
pop_assign_dict_missing = Model(PopAssignDictMissing, check_deadlock=False)
remove_list_dup = Model(RemoveListDup, check_deadlock=False)
remove_list_missing = Model(RemoveListMissing, check_deadlock=False)

"""Python keeps a reference where tanny copies a value: each of these fails in
Python, and tanny 0.13.0 passed each. They are refused until tanny follows
the reference.

Expected:
    constant: ERROR unsupported
    variable: ERROR unsupported
    source: ERROR unsupported
    augmented: ERROR unsupported
    appended: ERROR unsupported
    looped: ERROR unsupported
    stored: ERROR unsupported
    either: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Model, State, spec

DEFAULT: list[int] = [1]


@spec(init=Init(lambda s: s.xs == []))
@dataclass
class Constant:
    xs: State[list[int]]

    def step(self) -> Annotated[None, Action()]:
        self.xs = DEFAULT
        self.xs.append(2)
        assert len(DEFAULT) == 1


constant = Model(Constant, check_deadlock=False)


@spec(init=Init(lambda s: s.xs == [] and s.ys == []))
@dataclass
class Variable:
    xs: State[list[int]]
    ys: State[list[int]]

    def step(self) -> Annotated[None, Action()]:
        self.xs = self.ys
        self.xs.append(2)
        assert len(self.ys) == 0


variable = Model(Variable, check_deadlock=False)


@spec(init=Init(lambda s: s.xs == []))
@dataclass
class Source:
    xs: State[list[int]]

    def step(self) -> Annotated[None, Action()]:
        if len(self.xs) == 0:
            old = self.xs
            self.xs.append(1)
            assert len(old) == 0


source = Model(Source, check_deadlock=False)


@spec(init=Init(lambda s: s.xs == []))
@dataclass
class Augmented:
    xs: State[list[int]]

    def step(self) -> Annotated[None, Action()]:
        ys = self.xs
        ys += [1]
        assert len(self.xs) == 0


augmented = Model(Augmented, check_deadlock=False)


@spec(init=Init(lambda s: s.xs == [] and s.rows == []))
@dataclass
class Appended:
    xs: State[list[int]]
    rows: State[list[list[int]]]

    def step(self) -> Annotated[None, Action()]:
        if len(self.rows) == 0:
            self.rows.append(self.xs)
            self.xs.append(1)
            assert len(self.rows[0]) == 0


appended = Model(Appended, check_deadlock=False)


@spec(init=Init(lambda s: s.xs == [1] and s.n == 0))
@dataclass
class Looped:
    xs: State[list[int]]
    n: State[int]

    def step(self) -> Annotated[None, Action()]:
        if self.n == 0:
            for x in self.xs:
                if len(self.xs) < 3:
                    self.xs.append(x)
                self.n += 1
            assert self.n == 1


looped = Model(Looped, check_deadlock=False)


@spec(init=Init(lambda s: s.xs == []))
@dataclass
class Stored:
    xs: State[list[int]]

    def step(self) -> Annotated[None, Action()]:
        if len(self.xs) == 0:
            ys = []
            self.xs = ys
            ys.append(1)
            assert len(self.xs) == 0


stored = Model(Stored, check_deadlock=False)


@spec(init=Init(lambda s: s.xs == [1]))
@dataclass
class Either:
    xs: State[list[int]]

    def step(self) -> Annotated[None, Action()]:
        if len(self.xs) == 1:
            ys = self.xs or [0]
            ys.append(2)
            assert len(self.xs) == 1


either = Model(Either, check_deadlock=False)

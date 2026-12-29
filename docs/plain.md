# Plain code

How `tanny check --plain` reads a Python module that imports nothing from
Temporal Typing. This is a design: none of it is released yet
([#33](https://github.com/soasme/tanny/issues/33)).

```python
from typing import Literal

free = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]):
    global free
    if free == 0 or who in held:
        return
    held.add(who)
    free -= 1


def give(who: Literal["a", "b", "c"]):
    global free
    if who not in held:
        return
    held.remove(who)
    free += 1
    assert free <= 2
```

```sh
tanny check --plain pool.py
```

Tanny reads the file, never running it, and checks every state the calls
can reach from the module's initial values.

## The contract

The model is the program that imports the module and then calls its actions
one at a time, in any order, with any arguments of their domains, forever.

| | |
|---|---|
| State | Each module-level name bound once to a value and written by an action: rebound under `global`, or changed in place. A module-level object, `bank = Bank()`, gives one variable for each attribute its `__init__` sets. |
| Constant | A module-level name that nothing writes. |
| Initial state | The values the module binds, one state. |
| Action | A module-level function, or a method of a module-level object, that writes state. A name starting with `_` is a helper, as is a function that writes nothing. |
| Parameters | Every value of the hint: `bool`, `Literal[...]`, an `Enum`, and unions of them with `None`. Another type, `int` among them, is `ERROR missing-domain`. |
| Types | From the initial value; a hint, `owner: str \| None = None`, says more. A `None`, or an empty collection, with no hint is an error. |
| Step | What a call does. A call that changes no state is not a step: the early return of a guard. |
| Failure | A reachable call that fails an `assert` or raises: `FAIL assertion` or `FAIL runtime`, with the calls that lead to it. |

There is no other property to state: `always` and its kin are the
[roadmap](roadmap.md)'s next item. Deadlock is not checked, as a program
that has nothing left to do is not wrong.

A `raise` is a failure here, unlike in Temporal Typing, where it disables
an action: a plain program's writes before a `raise` stay, and Python code
that rejects a call returns early or lets its caller see the exception. A
module that rejects by raising gets a `FAIL runtime` naming it, never a
`PASS` of a program other than the one written.

`--plain` is asked for, not guessed: a module with no `Model(...)` is
checked today as having nothing to check, and helper modules are many.

## How it is checked

A second reader in `tanny-frontend` fills the same `Spec` and `Model` that
a Temporal Typing class gives, so translation, checking, traces and places
are the ones there are. Each state variable is a field; each action is a
method whose body is the function's, its names of state read as `self.name`
and keeping their place in the source.

What the module does at import that this reading does not cover, a call, a
loop, a second binding of a state name, is `ERROR unsupported`, as it is
today: a `PASS` is only of code Tanny read.

## How it is tested

`tests/plain_reference.py` imports the module in CPython and explores it:
each state, each action, each argument, from a copy of the state. For each
model in `tests/plain/` and for random ones, Tanny's verdict, state count
and shortest trace length must be CPython's, or Tanny's must be an `ERROR`
that a user can read.

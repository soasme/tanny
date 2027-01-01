# Properties of your own code

Design for the [roadmap](roadmap.md)'s item 2. Built: all but the constraints.
[plain.md](plain.md) says what `tanny check` does with code today.

## How a module states one

```python file=pool.py
from typing import TYPE_CHECKING, Literal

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


if TYPE_CHECKING:
    from tanny import always, eventually, fair, leads_to

    never_over = always(free <= 2)
    fair(give)
    returned = leads_to(free == 0, free > 0)
```

```sh
tanny check pool.py
```

```text
PASS pool.py::pool (extracted)  7 states; take.who ∈ {'a', 'b', 'c'}, give.who ∈ {'a', 'b', 'c'}
```

TypeScript does not support this yet: a `.ts` file is checked as a TypeScript specification.

The block never runs: Python imports nothing and calls nothing in it, and
the module is the program it was. Tanny reads it from the source. Its names
are those of a Temporal Typing specification, where one exists, so a reader
of either knows the other.

A convention on function names, `def always_never_over()`, was not taken: a
misspelled one would be an action with no property, and checked as nothing.

## What may be in the block

Only these. Anything else there is an `ERROR`, never skipped.

| Line | Meaning |
|---|---|
| `name = always(P)` | `P` holds in every state reached. |
| `name = always(S)`, `S` reading `prime(x)` | `S` holds of every step; `prime(x)` is `x` after it. |
| `name = always(eventually(P))` | `P` holds again and again. |
| `name = eventually(always(P))` | `P` holds from some point on. |
| `name = eventually(P)` | `P` holds some time. |
| `name = leads_to(P, Q)` | Whenever `P` holds, `Q` holds then or later. |
| `fair(f)` | A call of `f` that can change state from some point on, for ever, is made. |
| `strong_fair(f)` | The same, of a call that can change state infinitely often. |
| `name = state_constraint(P)` | States where `P` fails are checked, not explored from. |
| `name = action_constraint(S)` | Steps where `S` fails are not taken. |

The name is the property's in a verdict. `P` is an expression over the
module's state and constants, and helpers; `S` may also read `prime(x)`. A
predicate that calls an action, or binds a state's name inside it, is
refused.

## Fairness

None is assumed. A program may stop being called at any state, so without
`fair` most `eventually` and `leads_to` properties are `FAIL`.

`fair(take)`, where `take` has parameters, is fairness of "some call of
`take`", not of each argument; `fair(take("a"))` is of that one. The weaker
reading is the default, as an assumption too strong gives a wrong `PASS`.
Fairness of a helper, or of a function that is not an action, is an `ERROR`.

A call that changes no state is not a step, so it makes nothing fair.

A module with a `state_constraint` and a property over `eventually` or
`leads_to` is refused: a cycle that leaves the constraint is not seen.

## How it is built

The reader, in a file of its own beside `plain.rs`, fills the `Spec`'s
clauses and the `Model`'s fields as Temporal Typing's does, so checking,
traces and verdicts are the ones there are.

In the order: `always` over states, then over steps; liveness with
fairness; constraints. A line of a kind not yet built is `ERROR
unsupported`.

`tests/plain_reference.py` reads the block itself and judges each property on
the graph it explores: `always` on every state and step, liveness by a
search for a fair cycle, stuttering counted. Its generator writes
properties, and a run fails unless each kind has both `PASS` and `FAIL`.

The `tanny` wheel has no `tanny` module to import, so a type checker does not
find the names. A stub in the wheel fixes that, with no new package.

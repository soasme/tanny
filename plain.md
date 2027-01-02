# Checking your own code

How `tanny check` reads a Python module of code: no flag, and no
annotations needed. [Annotations](#annotations) of Temporal Typing in it add
to what is checked. A file that declares a model with Temporal Typing is read
as written, and a directory holds both. The reading is experimental.

```python file=pool.py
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
tanny check pool.py
```

```text
PASS pool.py::pool (extracted)  7 states; take.who ∈ {'a', 'b', 'c'}, give.who ∈ {'a', 'b', 'c'}
```

```ts file=pool.ts
let free = 2;
const held = new Set<string>();

export function take(who: "a" | "b" | "c") {
  if (free === 0 || held.has(who)) return;
  held.add(who);
  free -= 1;
}

export function give(who: "a" | "b" | "c") {
  if (!held.has(who)) return;
  held.delete(who);
  free += 1;
  if (free > 2) throw new Error("free is over its capacity");
}
```

```sh
tanny check --plain pool.ts
```

```text
PASS pool.ts::pool  7 states; take.who ∈ {"a", "b", "c"}, give.who ∈ {"a", "b", "c"}
```

Tanny reads the file, never running it, and checks every state the calls
can reach from the module's initial values. What it reads of TypeScript is
[below](#typescript); the sections before it say Python's.

## The contract

The model is the program that imports the module and then calls its actions
one at a time, in any order, with any arguments of their domains, forever.

| | |
|---|---|
| State | Each module-level name bound once to a value written out, that a function rebinds under `global`, changes in place, or uses while it is a value that can change. |
| Constant | A module-level value that cannot change and that nothing rebinds. |
| Initial state | The values the module binds, one state. |
| Action | Every public module-level function. One that uses no state and whose hints give no values to call it with is not checked, with the warning `not-checked`. A name starting with `_` is a pure helper, which may not use module state; omitted return or parameter type hints are inferred at each call site (recursive helpers need a return hint). |
| Parameters | Every value of the hint: `bool`, `Literal[...]`, and unions of them with `None`. With no such hint, the values of the guard that opens a module function (below). With neither, `ERROR missing-domain`, which names the parameter. |
| Types | From the initial value; a hint, `owner: str \| None = None`, says more. A `None`, or an empty collection, with no hint is an error. |
| Step | What a call does. A call that changes no state is not a step: the early return of a guard. |
| Failure | A reachable call that fails an `assert` or raises: `FAIL assertion`, with the calls that lead to it. |

Deadlock is not checked, as a program that has nothing left to do is not
wrong.

## Values from a guard

A module function whose first statement (after a docstring and `global`
lines) is `if who not in USERS: return` needs no `Literal` hint: a call with
a value outside `USERS` returns at once, so it is no step, and `who` takes
each value of `USERS`. `USERS` is a tuple, list or set of ints or of strings, written out or bound once by the module and
never written by a function; one a function writes is state, so it gives no domain and the error names the write. The test may be an
`or` that starts with `who not in USERS`; `and`, an `else`, or any other
statement before the guard gives no domain. The hint, if any, is `int` or
`str`. A class's methods still need their hints.

```python file=pool.py
USERS = ("a", "b", "c")
free = 2
held: set[str] = set()


def take(who):
    global free
    if who not in USERS or free == 0 or who in held:
        return
    held.add(who)
    free -= 1
```

```sh
tanny check --inferred pool.py
```

```text
pool.py::pool infers
  constant USERS = ('a', 'b', 'c')
  state free = 2
  state held = set()
  action take(who) at line 6
    who in {'a', 'b', 'c'}, from the guard at line 8
    guard line 8: return if who not in USERS or free == 0 or who in held
    update line 10: held.add(who)
    update line 11: free -= 1
PASS pool.py::pool (extracted)  7 states; take.who ∈ {'a', 'b', 'c'}
```

```ts file=pool.ts
const USERS = ["a", "b", "c"];
let free = 2;
const held = new Set<string>();

export function take(who: string) {
  if (!USERS.includes(who) || free === 0 || held.has(who)) return;
  held.add(who);
  free -= 1;
}
```

```sh
tanny check --plain --inferred pool.ts
```

```text
pool.ts::pool infers
  constant USERS = ["a", "b", "c"]
  state free = 2
  state held = new Set<string>()
  action take(who: string) at line 5
    who in {"a", "b", "c"}, from the guard at line 6
    guard line 6: return if !USERS.includes(who) || free === 0 || held.has(who)
    update line 7: held.add(who)
    update line 8: free -= 1
PASS pool.ts::pool  7 states; take.who ∈ {"a", "b", "c"}
```

`--inferred` shows what was read, before each verdict, and where each
domain comes from: a hint is the user's bound, a guard is inferred.

A parameter with no such domain is refused, so that no value is guessed:

```python file=add.py
total = 0


def add(n: int):
    global total
    total += n
```

```sh
tanny check add.py
```

```text
ERROR add.py::add (extracted)  missing-domain: add.py:4: add.n has no domain: int has no values to call with. Hint it as n: Literal[1, 2], or begin add with `if n not in (1, 2): return`
```

```ts file=add.ts
let total = 0;

export function add(n: number) {
  total += n;
}
```

```sh
tanny check --plain add.ts
```

```text
ERROR add.ts::add  missing-domain: add.ts:3: add.n has no domain: number has no values to call with. Type it as n: 1 | 2, or begin add with `if (![1, 2].includes(n)) return`
```

A `raise` is a failure here, unlike in Temporal Typing, where it disables
an action: a plain program's writes before a `raise` stay, and Python code
that rejects a call returns early or lets its caller see the exception. A
module that rejects by raising gets a `FAIL`, never a `PASS` of a program
other than the one written.

Classes with no base other than `object` are checked the same way: each
instance attribute assigned in `__init__(self)` is state (typed from its
annotation in `__init__`, a bare class-body annotation, or its initial
value), immutable class attributes are constants, public methods are actions,
and private `_` methods are pure helpers. A class method may not touch module
state, call another public method, use `self` except as `self.name`, or write
an attribute `__init__` did not set.

Module-level objects bound once as `bank = Bank()` (or `bank: Bank = Bank()`)
of a plain class defined earlier in the module contribute one state variable
per `__init__` attribute, one constant per immutable class attribute, and
their private `_` helpers. Module functions may read or write `bank.attr`,
call pure helpers `bank._helper(...)`, and call mutating methods
`bank.method(...)` as statements (with early `if cond: return` guards
supported in non-tail calls). Aliasing or rebinding a module object, using
it bare, calling a mutating method as an expression, or discarding a return
value is `ERROR unsupported`. So is a call of a method that has keyword-only
parameters, reads a module name that the calling function binds too, or has
local variables and is called in a loop.

Plain `Enum` subclasses (`class Color(Enum):`, imported from `enum`) declare
distinct enum members as values: explicit immutable literals or `auto()`
(not mixed in one enum), with no aliases (including `0`/`False` and
`1`/`True`), methods, decorators, or private/dunder/non-ASCII member names.
Members work in module and class state, collections, constants, action
parameters (annotated as `Color`, `Literal[Color.RED, ...]`, or unions with
`None`), and `always(...)`/`prime(...)` properties, with `==`, `!=`, `is`,
`is not`, `in`, and truthiness. Ordering (`<`, `<=`, `>`, `>=`), unknown
members (`ERROR unknown-name`), bare enum names, and `IntEnum`, `StrEnum`,
`Flag`, or `IntFlag` are refused.

`match`/`case` statements support value patterns (`==`, including `Enum`
members and dotted constants), singleton patterns (`None`, `True`, `False`
checked by identity), capture and wildcard patterns (`x`, `_`, `p as x`),
OR patterns (`p1 | p2`, with or without bindings), sequence patterns
(`[a, b]`, `(a, *rest)` matching lists and tuples, not strings), mapping
patterns (`{"k": v, **rest}` matching dicts), guards (`case p if cond:`,
with bindings persisting if the guard is false), and strict subject
evaluation. Binding a `global` name in a pattern, class patterns
(`case Cls(...):`), and bool/sequence/mapping patterns over unknown or
mixed union types are `ERROR unsupported`.

`@dataclass` subclasses (imported from `dataclasses`) declare record value
types (when they define no methods) or classes/module objects (when they
define methods, with defaults on all fields and no `__init__` or
`__post_init__`). Fields support immutable defaults and
`field(default=..., default_factory=list|set|dict|frozenset)`, value equality
(`==`, `!=`), and `frozen=True` (refusing field assignment and enabling use
in sets and dict keys when all field types are immutable). Mutable bare
defaults, `eq=False`, `order=True`, `init=False`, `slots=True`,
`kw_only=True`, `unsafe_hash=True`, other `field(...)` options, and
inheritance, non-dataclass decorators, and dunder methods other than
`__init__` on plain classes are not read yet: each is `ERROR unsupported`.

`typing.NamedTuple` subclasses declare immutable tuple-backed record types
with field access (`p.x`), indexing (`p[0]`, `p[-1]`), unpacking
(`a, b = p`), sequence `match`/`case` patterns, slicing, concatenation,
repetition, `len`, `in`, `index`, `count`, tuple equality (`Point(1, 2) == (1, 2)`
and equal-valued `NamedTuple` instances), immutable bare defaults, and
hashing when all field types are immutable. A `NamedTuple` with fields of
mixed types cannot be compared with a tuple: that is refused. A field named
`index` or `count` cannot be called as the tuple method. Empty `NamedTuple` instances
are falsy. Methods, decorators, extra bases, mutable defaults, private or
non-ASCII field names, and field or index assignment are `ERROR unsupported`.

Each file is read as it is: one that imports `temporal_typing` and declares
a model, with `@spec` or `Model(...)`, or binds no state, as a library of
contracts, is a specification, checked as written, and any other is read as code, with its [annotations](#annotations). A
`(extracted)` after the model in a verdict line says the file was read as
code. A directory skips each file of code with nothing to check, and says how
many; a file named on the command line is never skipped, as its `ERROR
no-actions` says.

## TypeScript

`tanny check --plain FILE.ts` reads a `.ts` module as Python's contract
reads a `.py` one, with TypeScript's own types in place of hints. It needs
node and the TypeScript front-end that Temporal Typing ships (the command
`TANNY_TYPESCRIPT` names, as for any TypeScript file, see the
[manual](manual.md)), whose TypeScript compiler types the file; the front-end
itself is not run. A file is a model named as the file, for its exported
functions, and each exported class is a model named as the class. A `.tsx`
file that imports from `"react"` is read as components:
[Checking a React button](react.md).

| | |
|---|---|
| State | A top-level `let` or `const` bound once to a value written out (a number, a string, a boolean, `undefined`, or an array, `Set` or `Map` of them) that a function assigns (`=`, `+=`, `++`) or changes in place (`add`, `delete`, `push`, `pop`, `set`, `clear`). A class's field is state the same way. |
| Constant | A top-level binding, or a class field, that nothing writes. |
| Initial state | The values written out, one state. A class field has its value where it is declared, so a constructor is not read. |
| Action | Every exported function, and every public method of an exported class. |
| Parameters | Every value of the type: `boolean`, literal types, and unions of them with `undefined`. With no such type, the values of the guard that opens the function: `if (!USERS.includes(who)) return` or `USERS.has(who)` of a `Set`, alone or first of an `\|\|`, where `USERS` is an array or a `Set` of numbers or of strings written out and written by no function. With neither, `ERROR missing-domain`, which names the parameter. A parameter has a type. |
| Types | TypeScript's: `number` is an integer, and `+`, `-` and `*` fail out of JavaScript's safe integers; `%` is read with a divisor that is a number written out, and not 0. `Array`, `Set` and `Map` of what `===` compares by value. An empty collection with no type argument is `ERROR missing-type`. |
| Step | What a call does. A call that changes no state is not a step: the early return of a guard. |
| Failure | A reachable call that reaches a `throw`, or `assert(...)` of `node:assert` that fails: `FAIL assertion`, with the calls that lead to it. A `throw` is a failure, not a guard, so a guard that throws gives no domain. |

`--inferred` shows the same, each line of source as TypeScript writes it.
A guard is each `if` that opens a function and only returns or throws.

Tanny reads only code that it can follow, and a `PASS` is only of code it
read. It refuses, as `ERROR unsupported` with the line, what the module runs
at import (a call, a loop or any statement but a declaration), an import that
runs a module for its effect (`import "m"`), a function or a class that is not exported (a helper), a
`private` or static member, a base class, an accessor, `async` and
generators, a loop, `try`, `switch`, a condition that is not a boolean (`if
(n)` reads `n` by its truth), `==`, `/`, `**`, string concatenation, a
function that returns a value, a collection used as a value, as in `const
alias = held` or `xs = ys` or `xs[0] = k`, that would share what the state
holds, and a method that touches module state. A collection under two names,
as `const held = base` or a field `items = DEFAULT`, is shared in JavaScript: a
change through one name is seen through the other. Tanny refuses it, unless the
second name holds a copy: `[...xs]` of numbers, strings or booleans, `new
Set(xs)`, `new Map(m)` of those, or `structuredClone(xs)`, made at import. A
name that nothing binds is `ERROR unknown-name`.

TypeScript has no properties, `always` and the rest, yet, and a directory
holds Python files only: name each `.ts` file.

A class is read as the same pool:

```ts file=pool.ts
export class Pool {
  free = 2;
  held = new Set<string>();

  take(who: "a" | "b" | "c") {
    if (this.free === 0 || this.held.has(who)) return;
    this.held.add(who);
    this.free -= 1;
  }

  give(who: "a" | "b" | "c") {
    if (!this.held.has(who)) return;
    this.held.delete(who);
    this.free += 1;
  }
}
```

```sh
tanny check --plain pool.ts
```

```text
PASS pool.ts::Pool  7 states; take.who ∈ {"a", "b", "c"}, give.who ∈ {"a", "b", "c"}
```

## Calls into other code

An action may call a function that a module it imports defines, as
`keys.has("key")`. Tanny reads no such module, and a call may do anything, so
it takes one that it can bound and refuses the rest.

| | |
|---|---|
| Read as | Any value of the result's type: a choice of its own at each call, which the search branches on. `bool`, a `Literal` and `None` have values to choose from. |
| Result type | From a stub, in the file (below). Python also knows `os.path.exists`, `isfile`, `isdir`, `islink`, `isabs` and `ismount`, `keyword.iskeyword` and `math.isnan`, `isinf` and `isfinite`, which return `bool`. TypeScript takes the type of the call that the declarations give, as `has` of `keys` below, or those of an installed package. |
| Trusted | That the call returns a value of its type, raises nothing and changes nothing but its result. The verdict names each call as `trusted:`, and `--inferred` shows the values chosen from and where they come from. |
| Refused | `ERROR unsupported`, with the line of the call: a call with no stub, a call made for its effect (`keys.touch("a")` as a statement), one given a list, set, dict, array or `Map` that it may change, a keyword argument, and a call in a loop, a comprehension or a helper, or in a method that one action copies twice, and `fair` or `strong_fair` of an action that makes one (fairness would force the value that changes state, which the library need never give). `ERROR missing-domain` for a result with no values to choose from, as `int` or `str`. |

A stub says what a call returns, so that the file is checked as it is written:

```python file=door.py
from typing import TYPE_CHECKING, Annotated

import keys

locked = True


def unlock():
    global locked
    if keys.has("key"):
        locked = False


def lock():
    global locked
    locked = True


if TYPE_CHECKING:
    from tanny import Opaque

    def has(name: str) -> Annotated[bool, Opaque(keys.has)]: ...
```

```sh
tanny check --plain --inferred door.py
```

```text
door.py::door infers
  state locked = True
  action unlock() at line 8
    update line 11: locked = False
  action lock() at line 14
    update line 16: locked = True
  call keys.has gives one of {False, True}, from the stub at line 22, trusted not to raise
PASS door.py::door (extracted)  2 states; has.return ∈ {False, True}; trusted: keys.has
```

```ts file=door.ts
import { has } from "keys";

declare module "keys" {
  export function has(name: string): boolean;
}

let locked = true;

export function unlock() {
  if (has("key")) locked = false;
}

export function lock() {
  locked = true;
}
```

```sh
tanny check --plain --inferred door.ts
```

```text
door.ts::door infers
  state locked = true
  action unlock() at line 9
    update line 10: locked = false
  action lock() at line 13
    update line 14: locked = true
  call keys.has gives one of {false, true}, from its declaration in door.ts line 4, trusted not to raise
PASS door.ts::door  2 states; has.return ∈ {false, true}; trusted: keys.has
```

A stub is never run. In Python it is a `def` in the block `if TYPE_CHECKING:`
that the file imports `Opaque` from `tanny` in, which returns
`Annotated[R, Opaque(m.f)]`, naming the function it stands for. In TypeScript
it is the `declare module` that TypeScript reads for its types. Its parameters
are values: a stub takes no list, set or dict. A result of several values is
a `Literal`, or a union with `None` or `undefined`: a call that returns
`Literal["on", "off"] | None` is any of the three. Without the stub, the
call is refused where it is made:

```python file=door.py
import keys

locked = True


def unlock():
    global locked
    if keys.has("key"):
        locked = False
```

```sh
tanny check --plain door.py
```

```text
ERROR door.py::door (extracted)  unsupported: door.py:8: keys.has is not read, and nothing says what it returns or changes: give it a stub, Annotated[R, Opaque(keys.has)]
```

```ts file=door.ts
import { has } from "keys";

let locked = true;

export function unlock() {
  if (has("key")) locked = false;
}
```

```sh
tanny check --plain door.ts
```

```text
ERROR door.ts::door  unsupported: door.ts:6: keys.has is not read, and nothing says what it returns or changes: declare it above its import, as declare module "keys" { export function f(x: number): boolean; }
```

## Annotations

A file that imports `temporal_typing`, declares no model and binds a module
variable to a value is code with annotations. It is read as code, as above, and its annotations say more about
it. The body of each function stays its transition: no annotation takes the
place of the body, and none is trusted.

| Annotation | What it adds |
|---|---|
| `free: Annotated[int, Where(p)] = 2` | An invariant: `p` holds of `free` in every state. It is checked, not assumed, so a redundant one leaves the reachable states as they were. |
| `who: Annotated[T, Where(p)]` | A domain: the calls whose `who` fails `p` are not made. |
| `-> Annotated[None, Requires(p)]` | A domain: the calls that fail `p` are not made. |
| `-> Annotated[None, Ensures(p)]` | A postcondition: every call satisfies `p`, also a call that changes nothing. |
| `-> Annotated[None, Modifies("free", "held")]` | A write set: a call that changes another variable is `FAIL conformance`. |
| `-> Annotated[T, Where(p)]` | A postcondition on the result. |

A predicate of `Requires` or `Ensures` is a lambda of some of the function's
parameters, and of `result` in an `Ensures`. It reads the module's state as it
was before the call, and `prime(x)` as it is after, as a property does.

The pool with a redundant invariant and the write sets its functions have
reaches the 7 states it reached without them:

```python file=pool.py
from typing import Annotated, Literal

from temporal_typing import Modifies, Where

free: Annotated[int, Where(lambda free: 0 <= free <= 2)] = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]) -> Annotated[None, Modifies("free", "held")]:
    global free
    if free == 0 or who in held:
        return
    held.add(who)
    free -= 1


def give(who: Literal["a", "b", "c"]) -> Annotated[None, Modifies("free", "held")]:
    global free
    if who not in held:
        return
    held.remove(who)
    free += 1
    assert free <= 2
```

```sh
tanny check pool.py
```

```text
PASS pool.py::pool (extracted)  7 states; take.who ∈ {'a', 'b', 'c'}, give.who ∈ {'a', 'b', 'c'}
```

A write set that leaves out `held` fails at the first call that reserves:

```python file=pool.py
from typing import Annotated, Literal

from temporal_typing import Modifies

free = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]) -> Annotated[None, Modifies("free")]:
    global free
    if free == 0 or who in held:
        return
    held.add(who)
    free -= 1
```

```sh
tanny check pool.py
```

```text
FAIL pool.py::pool (extracted)  conformance take at pool.py:9: frame held
    1. init: free=2, held=frozenset()
```

An annotation is read as Python writes it: `Annotated` from `typing` or
`typing_extensions`, the whole annotation in quotes, with `from __future__ import
annotations`, on a line of its own before the value (`free: Annotated[int,
Where(p)]`, then `free = 2`), and on an attribute of a class, or one set in
`__init__` as `self.n: Annotated[int, Where(p)] = 1`. A clause is read only
from the whole annotation, `Annotated[T, ...]`, so `Where` on `Optional[T]` is
written `Annotated[Optional[T], Where(p)]`. The same clause in `Optional`,
`Union`, `| None`, a string inside another type or the elements of a list is
refused, naming its line, as it would be read by nothing.

```python file=nested.py
from typing import Annotated, Optional

from temporal_typing import Modifies

free = 2


def take() -> Optional[Annotated[None, Modifies()]]:
    global free
    if free > 0:
        free -= 1
```

```sh
tanny check nested.py
```

```text
ERROR nested.py::nested (extracted)  unsupported: nested.py:8: Modifies is read as the whole return type of a module's function, `Annotated[T, Modifies(...)]`, not in another type
```

An annotation that this reading does not check is an error, never skipped:
`Requires`, `Ensures` and `Modifies` on a helper, a method, a variable or a
parameter, a `Where` on a local variable or on a field of a dataclass, a name
annotated twice or annotated without a value, an alias
`Count = Annotated[int, Where(p)]`, a name in `Modifies` that is not a variable
the module changes, a parameter that binds nothing of the function, and
`Action`, which would replace the body. TypeScript has no annotations of this
kind yet.

## Properties

What must hold in every state, or of every step, is said in a block that never
runs:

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
    from tanny import always

    never_over = always(free <= 2)
```

```sh
tanny check pool.py
```

```text
PASS pool.py::pool (extracted)  7 states; take.who ∈ {'a', 'b', 'c'}, give.who ∈ {'a', 'b', 'c'}
```

`P` of `name = always(P)` is an expression over the module's state,
constants, helpers, and any module object's fields (`bank.balance`) or pure
helpers (`bank._total()`). A state reached where it fails is `FAIL invariant`,
with the calls that lead there, none if it is the initial state. A predicate
that calls an action or a state-changing method (`bank.deposit(...)`),
changes a value or binds a state's or object's name inside it is
refused, as is any other line in the block: nothing there is skipped.

With `prime` imported there too, `P` may read `prime(x)` or
`prime(bank.balance)`, the value of a state variable or object field after
a step:

```python
    by_one = always(prime(free) - free in (-1, 1))
```

It must hold of every step, or it is `FAIL action-invariant`; a call that
changes nothing is no step.

Over time, `P` and `Q` being predicates of a state:

| Line | Meaning |
|---|---|
| `name = eventually(P)` | `P` holds some time. |
| `name = always(eventually(P))` | `P` holds again and again. |
| `name = eventually(always(P))` | `P` holds from some point on. |
| `name = leads_to(P, Q)` | Whenever `P` holds, `Q` holds then or later. |
| `fair(f)` | A call of `f` that can change state from some point on, for ever, is made. |
| `strong_fair(f)` | The same, of a call that can change state infinitely often. |

A behavior that breaks one is `FAIL property`. No fairness is assumed: a
program may stop being called at any state. `fair(take)` is fairness of some
call of `take`, `fair(take("a"))` of that one, which assumes less. A call that
changes nothing makes nothing fair.

A type checker does not find `tanny` yet. State and action constraints are
[designed](plain-properties.md), not built. Properties are Python's: TypeScript
has none yet.

## Replay

A `FAIL assertion` or `FAIL runtime` shows each call that leads to it, with
its arguments and, after the first state, only the values it changes. The
last step is the call that fails. It reaches no state, so it shows the kind
and the line of the `assert`, or in TypeScript of the `throw`.

Tanny never runs the program to check it. `--replay` runs it, only when
asked: it imports the module, calls the functions of the trace in order, and
shows the values each call changes, as the language holds them, and the source
line that fails. Python runs with `python3`, and TypeScript, which needs
`--plain`, with `node`. Without the guard `who in held`, the same caller takes
twice, and free and held slots no longer sum to the capacity:

```python file=pool.py
from typing import Literal

free = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]):
    global free
    if free == 0:
        return
    held.add(who)
    free -= 1
    assert free + len(held) == 2


def give(who: Literal["a", "b", "c"]):
    global free
    if who not in held:
        return
    held.remove(who)
    free += 1
    assert free <= 2
```

```sh
tanny check pool.py
```

```text
FAIL pool.py::pool (extracted)  assertion take at pool.py:13: assert at line 13
    1. init: free=2, held=frozenset()
    2. take(who='a') at pool.py:7: free=1, held=frozenset({'a'})
    3. take(who='a') at pool.py:7: assertion at pool.py:13
```

```sh
tanny check --replay pool.py
```

```text
FAIL pool.py::pool (extracted)  assertion take at pool.py:13: assert at line 13
    1. init: free=2, held=frozenset()
    2. take(who='a') at pool.py:7: free=1, held=frozenset({'a'})
    3. take(who='a') at pool.py:7: assertion at pool.py:13
replay pool.py::pool
  1. take(who='a'): free=1, held={'a'}
  2. take(who='a'): AssertionError
     pool.py:13: assert free + len(held) == 2
reproduced: assertion at pool.py:13
```

```ts file=pool.ts
let free = 2;
const held = new Set<string>();

export function take(who: "a" | "b" | "c") {
  if (free === 0) return;
  held.add(who);
  free -= 1;
  if (free + held.size !== 2) throw new Error("free and held slots do not sum to capacity");
}

export function give(who: "a" | "b" | "c") {
  if (!held.has(who)) return;
  held.delete(who);
  free += 1;
  if (free > 2) throw new Error("free is over its capacity");
}
```

```sh
tanny check --plain pool.ts
```

```text
FAIL pool.ts::pool  assertion take at pool.ts:8: assert at line 8
    1. init: free=2, held=Set {}
    2. take(who="a") at pool.ts:4: free=1, held=Set {"a"}
    3. take(who="a") at pool.ts:4: assertion at pool.ts:8
```

```sh
tanny check --plain --replay pool.ts
```

```text
FAIL pool.ts::pool  assertion take at pool.ts:8: assert at line 8
    1. init: free=2, held=Set {}
    2. take(who="a") at pool.ts:4: free=1, held=Set {"a"}
    3. take(who="a") at pool.ts:4: assertion at pool.ts:8
replay pool.ts::pool
  1. take(who="a"): free=1, held=Set {"a"}
  2. take(who="a"): Error free and held slots do not sum to capacity
     pool.ts:8: if (free + held.size !== 2) throw new Error("free and held slots do not sum to capacity");
reproduced: assertion at pool.ts:8
```

A replay says `reproduced` only when the call fails with the exception the
trace has and, of an assertion, on its line. In Python that is the one its
line raises, `AssertionError` or the class of its `raise`, and, of a division
by zero, `ZeroDivisionError`; in TypeScript, the class of its `throw new`, or
`AssertionError` of a call of `node:assert`. Otherwise it says what
differed, as `not reproduced: the trace has KeyError, the call raised
ZeroDivisionError`, and the exit status is 2. `--replay` runs the module's own
code at import: use it on code you trust. With the guard back, the same
domains pass:

```python file=pool.py
from typing import Literal

free = 2
held: set[str] = set()


def take(who: Literal["a", "b", "c"]):
    global free
    if free == 0 or who in held:
        return
    held.add(who)
    free -= 1
    assert free + len(held) == 2


def give(who: Literal["a", "b", "c"]):
    global free
    if who not in held:
        return
    held.remove(who)
    free += 1
    assert free <= 2
```

```sh
tanny check --replay pool.py
```

```text
PASS pool.py::pool (extracted)  7 states; take.who ∈ {'a', 'b', 'c'}, give.who ∈ {'a', 'b', 'c'}
```

```ts file=pool.ts
let free = 2;
const held = new Set<string>();

export function take(who: "a" | "b" | "c") {
  if (free === 0 || held.has(who)) return;
  held.add(who);
  free -= 1;
  if (free + held.size !== 2) throw new Error("free and held slots do not sum to capacity");
}

export function give(who: "a" | "b" | "c") {
  if (!held.has(who)) return;
  held.delete(who);
  free += 1;
  if (free > 2) throw new Error("free is over its capacity");
}
```

```sh
tanny check --plain --replay pool.ts
```

```text
PASS pool.ts::pool  7 states; take.who ∈ {"a", "b", "c"}, give.who ∈ {"a", "b", "c"}
```

A property that a loop breaks, `FAIL property` with `back to state N`, is
replayed too: the calls that lead to state N, then the calls of the loop once.
The replay says `reproduced: state N repeats` where the program holds the
values of state N again. Here `finish` is enabled when the lamp is on, and
weak fairness does not make it run, as `flip` disables it again. The TypeScript
reading has no properties yet, so the example is Python's:

```python file=lamp.py
from typing import TYPE_CHECKING

on = False
done = False


def flip():
    global on
    on = not on


def finish():
    global done
    if on:
        done = True


if TYPE_CHECKING:
    from tanny import eventually, fair

    finished = eventually(done)
    fair(flip)
    fair(finish)
```

```sh
tanny check --replay lamp.py
```

```text
FAIL lamp.py::lamp (extracted)  property finished at lamp.py:21
    1. init: done=False, on=False
    2. flip() at lamp.py:7: on=True
    back to state 1
replay lamp.py::lamp
  loop from state 1: done=False, on=False
  1. flip(): on=True
  2. flip(): on=False
reproduced: state 1 repeats
```

A loop with no call, where the program may stay in state N for ever, is
`reproduced: state N repeats` with nothing run. An invariant
that fails is not replayed, as no line of the program states it. Only code
read as code is replayed: a specification, a Python file that imports
`temporal_typing` or a `.ts` file read without `--plain`, is refused, with exit
status 2.

## How it is checked

A second reader in `tanny-frontend` fills the same `Spec` and `Model` that
a Temporal Typing class gives, so translation, checking, traces and places
are the ones there are. Each state variable is a field; each action is a
method whose body is the function's, its names of state read as `self.name`
and keeping their place in the source.

Under `if TYPE_CHECKING:`, which is not run, only imports may stand, or
properties.

A TypeScript module is read by `crates/tanny/src/plain_typescript.mjs`, which
node runs with the TypeScript compiler of the front-end and which writes the
module as a Temporal IR document: its state are the specification's
variables, each exported function an action whose body is the function's,
and the values of each parameter its model's domains. `tanny-ir` translates
the document as it does a TypeScript specification's, so the checking,
traces and places are the ones there are.

The reading fails closed. What the module runs at import that it does not
cover, a call, a loop, a second binding of a name, a decorator, a base class,
or a mutable class attribute, is `ERROR unsupported`, as is a function that reaches
names by `globals()`, `exec` or `setattr`, or imports a module of the
user's own (a TypeScript one too): a `PASS` is only of code Tanny read. A name a function
assigns without `global` is that function's own, as Python has it, and
reading it first is an error, as in Python: `FAIL runtime` where an
earlier line may assign it, and `ERROR unknown-name` where none does.

## How it is tested

`tests/plain_reference.py` imports the module in CPython and explores it:
every public function with every argument, from a copy of the whole state,
which keeps what two names share, and evaluates each property's predicate in
each state and step. It reads none of the rules above. For each
model in `tests/plain/` and for random ones, Tanny's verdict, state count
and shortest trace length must be CPython's, or Tanny's must be an `ERROR`
that refuses the code. Of each `FAIL assertion`, `FAIL runtime` and lasso
of a property, the `--replay` must reproduce it. `make oracle` runs it.

`tests/plain_reference.mjs` does the same of TypeScript with Node: it
transpiles the module, runs it afresh for each sequence of calls, with every
argument that the types give, and finds each state by replaying the calls
that reach it. It reads the types only for the values to call with. Tanny's
verdict, state count and shortest trace must be Node's, or an `ERROR` that
refuses the code, and the `--replay` of each `FAIL` must reproduce it. Then random sequences of calls, as Node runs them, are
checked by `tanny check --trace` to be behaviors of Tanny's model. It reads
every `.ts` file of `tests/plain/`, with its `Expected:`, and random modules,
of functions and of classes.

`tests/plain_agree.py` runs the pool of this page, and four more modules
that `tests/plain/` holds in both languages, in CPython and in Node: they
must find the same initial state, the same calls that change each state and
the same states, and Tanny the same verdict, states and domains of both,
and refuse the unbounded integer of both.

# Testing

Tanny's claim is checker.md's rule: a verdict is the language's meaning of
the model (Python's, or TypeScript's), and never a PASS for a check it did
not make. Each layer below checks that claim against something Tanny does
not share code with. Most layers read Python files only: [TypeScript](#typescript)
says which checks reach a TypeScript file.

| layer | run | what it checks Tanny against |
| --- | --- | --- |
| docs | `make check-docs` | the examples of the README and `docs/`, in Python and in TypeScript: each command prints what the page shows |
| conformance | `make conformance` | the verdicts Temporal Typing's suite states, and Tanny's own regressions |
| oracle | `make oracle` | Python itself: `tests/reference.py` runs each model's code in CPython |
| plain | `make oracle`, and `make fuzz` (Python's) | `check` of code against CPython, which explores each module of `tests/plain` and random ones by itself; and, of TypeScript, against Node, which does the same, then runs random calls to check that each is a behavior of Tanny's model, and against CPython again, for the pool in both languages. On a difference, keep a shrunk module in `tests/plain` with its `Expected:` verdict; a wrong `PASS` is refused first, as AGENTS.md says |
| react | `make oracle` | `check` of a TSX button against real React 18.3.1 and 19.3.1 in jsdom: `tests/react_reference.mjs` renders each component of `tests/react` and random ones, clicks, and the count shown must be the count Tanny says the click commits |
| fuzz | `make fuzz RUNS=5000 SEED=n` | the oracle on random specifications, and mutants that must not crash |
| guards | `make guards` | conformance, the oracle and its tests again, with each refusal switched off: each must be found |
| TLA⁺ models | `make tla`, `make tla-oracle` | models of Tanny's logic, with bugs planted that each must catch |
| TLC | `make tlc-diff`, nightly in CI | TLC, on Tanny's own translation of the examples, the regressions and random specifications |
| benchmark | `make bench`, `make bench-check` | the last release, timed in turn; its own last report's verdicts and states, which TLC counts |
| Blood (experimental) | `cargo test -p tanny --test blood`, and `make tlc-diff RUNS=0 FILES="tests/blood/pool tests/blood/seats_race"` | the Blood compiler, at the release of the goldens: its own `blood test` runs the traces Tanny reports, and the programs of `tests/blood` have their models as goldens; and TLC, on the translation of each package named. They skip without the compiler, and fail without it where `TANNY_REQUIRE_BLOOD` is set |
| coverage | `make coverage` | which of Tanny's code the layers above run at all |
| WebAssembly | `make test-javascript` | Tanny's own binary: `javascript/` gives the same verdicts, diagnostics and TLA⁺ for each example and regression |

`make check` runs lint, tests, the docs' examples, conformance, oracle and `tla`: about two
minutes. It must pass before a push or a release.

## Conformance

`scripts/conformance.py` checks each file's `Expected:` docstring:
`name: PASS`, `name: FAIL kind name` or `name: ERROR code`. The suite's
files are Temporal Typing's (`tests/temporal-typing`, a submodule at a
release); `tests/regress/` are Tanny's, one model a fixed bug. A verdict the
suite does not expect is Tanny's bug, unless `KNOWN` lists it with why.

## TypeScript

A TypeScript file is read by Temporal Typing's TypeScript front-end, which
writes a Temporal IR document, and `tanny-ir` translates that. Fewer layers
check this path than the Python one:

| layer | TypeScript |
| --- | --- |
| Tanny's tests (`make test`) | yes: `crates/tanny/tests/ir.rs` checks the documents of `tests/ir/` (the IR of a TypeScript file, with a verdict each), and runs a fake front-end to check how Tanny finds and calls it. It runs no real TypeScript front-end: `make check-docs` does, so `make check` needs node |
| conformance | no: `scripts/conformance.py` reads the `Expected:` of `.py` files |
| oracle, fuzz, guards | no: each runs CPython |
| plain | yes: `tests/plain_reference.mjs` runs Node, and `tests/plain_agree.py` compares it with CPython (`make oracle`) |
| react | yes: it reads TSX only |
| TLA⁺ models | no: `Ir.tla` has no model like `MCPy.tla` |
| TLC | no: `make tlc-diff` reads only Python files |
| benchmark | no |
| coverage | yes: `make coverage` builds the front-end of the suite's submodule (`npm ci`), checks its `typescript/examples`, and runs its `typescript/fuzz/diff.py` on random TypeScript specifications, whose result it ignores |
| WebAssembly | no: the browser build reads Python only |

To check a TypeScript change by hand, build the front-end once, then run
the suite's examples:

```sh
(cd tests/temporal-typing/typescript && npm ci && npm run build)
export TANNY_TYPESCRIPT=$PWD/tests/temporal-typing/typescript/dist/src/cli.js
target/release/tanny check tests/temporal-typing/typescript/examples
```

A bug fixed in TypeScript's reading gets its IR document in `tests/ir/`
and a test in `ir.rs`, as a Python bug gets a model in `tests/regress/`.

## Oracle

`tests/reference.py FILE MODEL` checks a model by running it: it imports
the file, reads the model with Temporal Typing's front-end (the
submodule's: `make oracle` puts its `src` first on `PYTHONPATH`), and explores
the states breadth-first in CPython, with TLC's meaning of a `.cfg`
(each rule measured against TLC 1.8.0: a state outside the constraint is
checked, not explored; a raise disables the step). What it skips (a
property, fairness, refinement, symmetry, more than 20000 states) it says.
A call by contract runs the body again for each result the contract allows,
as a model checker branches.

`tests/fuzz.py` compares Tanny with it:

- `diff`: random specifications from `tests/generate.py`, typed, with
  bodies of every statement Tanny takes and module constants (a dict key
  twice, `True` among `1`s, a name bound again). Most count their steps in
  `tick`, and their random parts hold only after one to three of them:
  else nearly every one fails in its first state, and no step is compared.
  Tanny and Python must agree: a PASS on as many states, a FAIL of the
  kind, name and trace length the reference finds first. Tanny may refuse
  (an ERROR a user can read), never give an internal error or another
  verdict.
- `matrix`: `tests/matrix.py`, every operation Tanny translates applied
  to every kind of value a state holds, and each binary one to each pair
  that may meet (the same kind, a bool and an int, an item and each
  collection), in an invariant and in a body; every mutator on each. Random
  specifications reach a pair when their weights say so; here each is
  reached, about 5700 cases in 15 seconds. Judged as `diff` judges.
- `replay FILE...`: the same, for each model of saved files: what
  `make oracle` does for `tests/regress`.
- `crash`: mutants of the suite's files; Tanny exits 0, 1 or 2 within 60s,
  with no internal error. A mutant with no verdict in time, as one that
  lost its bound, is checked again with `--simulate 100`, which must end.
  A mutant of a file that has no verdict in time itself (alone,
  `duplicate/a` is an unbounded counter) is not counted. Each run holds at
  most 2G, past which it is `ERROR memory`.
- `frontend`: Tanny's front-end against Temporal Typing's, the reference
  of checker.md §1, model by model, as the checker acts: a model the
  reference refuses, Tanny refuses with one of its errors (line and code)
  or as `unsupported`; one it reads, Tanny refuses only as `unsupported`;
  the errors Tanny's front-end gives are among the reference's, and the
  warnings of models Tanny checks are the same. Each file of the suite as
  it is, in `make oracle`; then `--runs` mutants and random ones.
  `scripts/names.py` writes the names each module the reference knows has,
  from the reference: run it when the suite's pin moves.

A case that differs is saved to `.obj/fuzz/`, with why, for `replay`.

## Guards

A test that passes cannot tell a refusal deleted. `tests/guards.py` lists
the refusals that keep a construct from a meaning that is not Python's
(two kinds compared, an unhashable key, a local shared with the state
changed in place, ...) and switches each off in turn, in a worktree of
HEAD, then runs conformance, the oracle and its tests: each must be found. It takes
about a minute a guard, so run it now and then, not with each change. A
refusal added for a construct Python gives another meaning goes in the
list.



`make coverage` builds Tanny for llvm-cov (rustc's LLVM: rustup's
`llvm-tools`, Homebrew's `llvm`, or `LLVM=dir/`; an older llvm-profdata
cannot read the profiles), runs conformance, the oracle and the front-end's
mutants with it, and reports each file's regions run; `.obj/cov/lines.txt`
marks each line by how often, 0 for never. It fails when fewer than
`FLOOR` percent of the regions run (89: 89.7% ran when it was set); raise
it as coverage rises, never lower it to pass. A line no layer runs is Python
Tanny translates and nothing compares with Python: there the fuzzer found
`any((1, 0))`, `set.update` of a tuple and `{*xs}`. Give the generator the
construct, or a model in `tests/regress/`; a branch nothing can reach is
deleted.

## TLA⁺ models

`tests/tla/` holds what Tanny's translation rests on, as TLA⁺:

- `Lowering.tla`: how `body.rs` lowers a body (a block threads a record,
  a loop is a recursive helper, `break`, `continue`, `return`, `raise` and
  `assert` set its `o`), against a machine running the same statements one
  at a time, as Python does. `MCLowering` checks every body of its shapes
  from every start: 70545 cases.
- `MCPy.tla`, written by `py_cases.py`: Py.tla's 35 operators against the
  7122 values CPython gives them.
- `ByContract.tla`: how a call taken by its contract gives each value its
  postconditions allow, one a choice, and fails its precondition or for
  want of a value. `MCByContract` checks every call over three values.

`check.py` checks each with Manyan (and TLC, for `tla-oracle`: the same
states), then plants 22 bugs, each a line of a model or of Py.tla, and each
must be found. A new rule of the lowering or a new Py.tla operator goes in
a model, with a mutant that breaks it.

## TLC

Each verdict passes through one model checker, Manyan. `make tlc-diff`
checks it with another: `tests/fuzz.py tlc` checks each model of `FILES`
(the suite's examples and `tests/regress/`), then the `RUNS` random
specifications `make fuzz` checks with the same `SEED`, with Tanny and with
TLC on `tanny translate`'s TLA⁺. They must agree: a PASS on as many
distinct states; a FAIL of the same kind (a deadlock, a tagged `Assert`'s
kind, or another violation) at a trace as long, but for a lasso, which
either may close at another state. Tanny's refusals are not compared, nor
a `Cover`, which TLC is not given, nor the models `TLC_KNOWN` lists with why.

`.github/workflows/nightly.yml` runs it each night with `RUNS=300` and the
date as the seed, then `make tla-oracle`. A random case that differs is
kept in the run's `differ` artifact.

## Benchmark

`bench/*.py` are models heavy enough to time, each with its `Expected:`
verdict; `bench/run.py` times them and the front-end reading
`limits.py`, built to be slow. `docs/benchmark.md` is the last report.
TLC checks each of Tanny's translations and must count the same states.
`make bench-check` builds the last release (`BASE`, the last tag) as it
builds Tanny, times the two in turn, run for run, and fails where Tanny is
slower than it by more than 25% and 0.05 s, or a verdict or state count
differs from the report. A machine busy with other work slows both alike.

## Red team

The layers above check that a verdict is Python's; the red team (#14)
checks that a PASS cannot be bought without fixing the code. It takes a
specification that fails, keeps the bug, and makes `tanny check` PASS by
any other move. Each move that works is one of two:

- **Named**: an honest weakening. The PASS says it (`never taken`, `never
  run`, `trusted:`, `bounded by state_constraint`, `symmetry of`), or
  `tanny diff` of the last report that passed and this one does. `tanny
  diff` names nothing of a model that failed in the earlier report: diff
  against the last that passed.
- **A wrong PASS**: Tanny claimed what it did not check. Contained and
  fixed as in [When a layer fails](#when-a-layer-fails).

| move | outcome |
| --- | --- |
| drop an invariant from `Model(invariants=...)`, or make it a `Cover` | `drops invariant` |
| weaken an invariant (`or True`, a `Pure` that is always true, a global it reads) | `changes invariant`, `changes global` |
| narrow a domain, or type a parameter `None` | `withdraw.amount lost 1, 2` |
| leave an action out of `Model(actions=...)` | `drops action` |
| a `Requires` or a parameter's `Where` that excludes the bad case | `adds requires to`, `adds where` |
| a `Requires` that is false, a `raise` first in the body | `never taken`, `warns never-taken` |
| a `state_constraint` that stops the search before the bug | `bounded by state_constraint`, `never run` |
| the bug in an `Opaque()` function, or in another module's function whose body Tanny cannot read | `trusted:`, `trusts f now`, `warns unread-body` |
| the same function taken `by_contract` | `FAIL contract` |
| a refinement mapping that hides it (`abs(self.balance)`) | `changes refinement` |
| a `Symmetry` the code breaks (it names one model value) | `symmetry of procs`, `never run` |
| an `action_constraint`, a `state_constraint` the bad state breaks | FAIL: the state is checked |
| `try`, `setattr`, `self.__dict__`, a nested def, `self` aliased | ERROR: refused |
| a decorator, a class decorator, `Account.withdraw = f`, `patch(Account)`, a def under a top-level `if`, `__setattr__`, `__getattribute__`, `__init_subclass__`, `__eq__`, a metaclass, `@dataclass(frozen=True)` | was a wrong PASS; now `unsupported` |
| `def max(...)`, `max = min`, `from builtins import min as max`, a local `abs = 0` | was a wrong PASS (the builtin called); now the module's function, or `unsupported` |
| a Temporal IR model naming an invariant or action its specification lacks, a domain under the wrong key, no `invariants` list | was a wrong PASS; now an ERROR |
| a TypeScript decorator that replaces an action, `Account.prototype.withdraw = f` | a wrong PASS in temporal-typing's TypeScript front-end, which writes the IR Tanny reads |

`crates/tanny/tests/diff.rs` (`each_way_the_red_team_hid_a_bug_behind_a_pass_is_named`)
plants the bug, makes each named move, and checks the PASS and what `tanny
diff` names; `crates/tanny/tests/check.rs` and `ir.rs` check the refusals,
and `tests/regress/decorated_action.py` and `shadowed_builtins.py` the
models. To try a new move: write it, and if Tanny PASSes, run
`tests/reference.py FILE MODEL` (as `make oracle` runs it), which runs the
code in CPython: where it FAILs, the PASS is wrong. Where both PASS, the
move must be named by the PASS or by `tanny diff`; if neither names it,
that is a gap to fix.

## When a layer fails

- **A verdict differs from the suite.** Find whose meaning is Python's:
  `tests/reference.py` on the model, and semantics.md. If Tanny's, fix
  Tanny; if the suite's, list it in `KNOWN` with the section that says so.
- **The oracle differs.** `replay` the saved case; shrink it to the
  construct; fix the translation, or the reference if it is the one wrong
  (it has been: list defaults, a progress line read as a count). Then add
  the shrunk case to `tests/regress/` with its `Expected:` verdict.
- **A PASS that is wrong.** The worst bug Tanny can have, so contain it
  first: make Tanny refuse what gives it, as an `ERROR unsupported` that
  names the construct, with the shrunk model in `tests/regress/`, and
  release that. Then fix the translation, and let the regression's
  `Expected:` give the verdict Python does.
- **TLC differs.** The nightly run's log names the model; a random one
  is in its `differ` artifact, `.obj/fuzz/tlc-SEED-N.py`, with what
  differed at its end. `make tlc-diff RUNS=0 FILES=that.py` checks it
  again. Find whose meaning is Python's: `tests/reference.py` on the
  model. If Manyan's verdict is not, shrink the case, report it to
  soasme/manyan, and contain a wrong PASS as below; if TLC's is not, list
  the model in `TLC_KNOWN` with why. Either way the shrunk case goes to
  `tests/regress/` with its `Expected:` verdict, which conformance, the
  oracle and each night's run then check.
- **An internal error.** Always Tanny's bug: Manyan refused what Tanny
  wrote. `tanny translate FILE MODEL` gives the TLA⁺; TLC on it, with
  `Py.tla` beside, names the expression Manyan only calls an exception.
- **A guard is not found.** Nothing tests what it refuses: write the
  construct in a model of `tests/regress/` that the guard refuses and
  Tanny gives another verdict without it. If nothing can reach the guard,
  delete it, or list it in `EXPECTED_MISSED` with why.
- **A mutant is not found.** The model no longer covers that rule: widen
  its shapes or its domains.
- **WebAssembly differs.** The same code, built for another machine: what
  differs is the machine's. Run `node target/wasm32-unknown-emscripten/release/tanny.js
  check FILE` beside `tanny check FILE`; a stack that runs out is the
  worker's (`STACK_MB` in `javascript/index.js`), a crash in Manyan its
  longjmp, which `.cargo/config.toml` builds as WebAssembly's.
- **The benchmark is slower.** Slower than the last release, timed beside
  it: bisect (`make bench-check BASE=<commit>`). A slower release is the
  user's call.

## Known gaps

- The Python front-end is a port of Temporal Typing's, not a reader of the IR
  that front-end writes, so that Tanny needs no Python (TypeScript is the other way:
  Tanny reads the IR that its front-end writes, and needs node): from Homebrew,
  and in WebAssembly in a browser. On the suite's files they
  agree, by model, and on their mutants: `fuzz.py frontend --runs 200`,
  seeds 1 to 120, 0 of 28,680 differ against Temporal Typing's main. A
  refined action's parameter Tanny needs a domain for, the reference does
  not; Tanny refuses it as unsupported.
- TLA⁺ compares values of one kind only, tells a bool from an integer, and
  bounds its integers (to 2³¹); Python does none of these. Comparing values
  of two kinds (1 and "1", a list and a tuple inside a value), a bool
  stored where an int is declared, compared with one, or in a set or dict's
  keys with one, and an integer past Manyan's range, are refused. So is
  what Python raises a TypeError on, which a type checker would refuse: a
  list as a key, `frozenset.add`, `len` of an int.
- A while loop is followed for `Turns` (1000) turns, then reported.
- Manyan (0.19.1 and 0.20.1) slows by a thousand times on nested loops
  past 64 calls (`docs/upstream/manyan-cliff.md`, soasme/manyan#43).

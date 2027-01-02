# Changelog

## Unreleased

- `tanny check --plain` reads a TSX button and its `useState` setter, maps the click and its captured values to [React.tla](https://github.com/soasme/React.tla), and says the count one click commits in React 18.3.1 and 19.3.1 (`setCount(count + 1)` twice commits 1, two updaters commit 2); it refuses any other React version and any code it does not read, among them a name that hides the state or its setter, as a handler's parameter ([#82](https://github.com/soasme/tanny/issues/82)).
- `tanny check` and `tanny translate` read a Blood package with Blood's compiler (experimental, and not part of a release until the maintainer says so): the state struct and the public functions that take it as `mut`, loops, branches, `match`, overflow traps and `assert`s, and two tasks that share a state of atomics, as [docs/blood.md](docs/blood.md) says. It refuses by name `fails`, effects, `fork`, `Mutex`, collections and strings.

## 0.17.0

- `tanny check` reads the Temporal Typing annotations of a Python file of code: `Where` on a variable is an invariant and on a parameter a domain, `Requires` limits the calls, `Ensures` and `Where` on a result are checked of every call, and `Modifies` is a write set that a call must keep, with the body as the transition ([#90](https://github.com/soasme/tanny/issues/90)).
- `tanny check` reads an annotation of a Python file of code as Python writes it: from `typing_extensions`, in quotes, postponed, on a line of its own before the value, on an attribute of a class; one it cannot read, as a clause in `Optional`, `Union` or `| None`, an alias, a local variable or a field of a dataclass, is `ERROR unsupported` naming its line, never skipped ([#90](https://github.com/soasme/tanny/issues/90)).
- `tanny check --plain --replay` runs a TypeScript module with node and shows the same report as for Python: each call, the values it changes, and `reproduced` only where the same exception type is thrown on the same line ([#33](https://github.com/soasme/tanny/issues/33)).
- `tanny check --replay` runs a failed property of a loop: the calls up to the loop, then the loop once, and says which state repeats ([#33](https://github.com/soasme/tanny/issues/33)).
- `tanny check --plain` reads a call into a third-party function as any value of its result's type, when a stub or its declared types give the result and the call changes nothing, and refuses one whose effect is unknown, in Python and TypeScript ([#82](https://github.com/soasme/tanny/issues/82)).
- Refuse `fair` and `strong_fair` (`weak_fairness` and `strong_fairness` in Temporal Typing) of an action that calls a library function or a function by its contract: fairness would force a value the function need never return, and a liveness property passed wrongly.
- `tanny check --plain` refuses a TypeScript collection bound to a second name, as `const held = base`, unless it is a copy (`[...xs]`, `new Map(m)`, `structuredClone(xs)`), and keeps the last value of a Map key written twice.
- `tanny check --plain` ends the trace of a failing assertion or runtime error in the call that fails, shows only the values each step changes, and `--replay` runs the original program, with no `--plain`, and says `reproduced` only where it fails with the exception and on the line the trace has ([#33](https://github.com/soasme/tanny/issues/33)).
- `tanny check` reads each Python file as it is: one that imports Temporal Typing is checked as written, any other is extracted and checked, with `(extracted)` in its verdict lines; a directory skips files with nothing to check and says how many. `--plain` changes nothing for Python, and still asks for a TypeScript module to be read as code.
- Manyan stays pinned to 0.35.2, as in 0.16.0.

Release checks (local run, Linux):

- `make check`: 509/509 verdicts as expected; 272 regression cases, 5751
  matrix cases, 1581 shared-value cases, 300 random specifications, 66
  front-end files, and 216 plain models with 1500 random modules agree with
  Python, 0 differ; 57 TypeScript plain models with 100 random modules, 0
  differ; 23/23 planted bugs found in the TLA+ models.
- `make fuzz RUNS=10000 SEED=31347`: 10000 random specifications, 0 differ
  (0 skipped); 10000 mutants, no crash or internal error (143 had no verdict
  in time and ended with `--simulate`); 216 plain models and 10000 random
  modules, 0 differ.
- `make coverage`: 89.61% of regions (floor 89%).
- `make tla-oracle`: Manyan and TLC agree on MCByContract (128 states),
  MCLowering (70545) and MCPy (7289); 23/23 planted bugs found.

## 0.16.0

- `tanny check --plain` checks a TypeScript module: top-level `let` and `const` state and class fields are the state, exported functions and public methods the actions, and their types or the guard that opens a function give the values to call with ([#33](https://github.com/soasme/tanny/issues/33)).
- Warn `never-triggered` where a PASS leaves a `leads_to` whose condition no reachable state satisfies, in Python, TypeScript and `--plain` models ([#79](https://github.com/soasme/tanny/issues/79)).
- `tanny check --plain` takes a parameter's values from the guard that opens its function, and `--inferred` shows the state, domains, guards and updates it read ([#33](https://github.com/soasme/tanny/issues/33)).
- The docs show each example in Python and TypeScript as tabs, with the command and its output, which `make check-docs` checks.
- `tanny check --plain` checks `_` helpers without type hints, inferring their types at each call ([#33](https://github.com/soasme/tanny/issues/33)).
- Manyan stays pinned to 0.35.2: later libraries check some models up to 6x slower ([soasme/manyan#1697](https://github.com/soasme/manyan/issues/1697), [#2121](https://github.com/soasme/manyan/issues/2121)), and neither is fixed.

Release checks (local run, Linux):

- `make check`: 503/503 verdicts as expected; 266 regression cases, 5751
  matrix cases, 1581 shared-value cases, 300 random specifications, 66
  front-end files, and 191 plain models with 1500 random modules agree with
  Python, 0 differ; 23/23 planted bugs found in the TLA+ models.
- `make fuzz RUNS=10000 SEED=31346`: 10000 random specifications, 0 differ
  (0 skipped); 10000 mutants, no crash or internal error (125 had no verdict
  in time and ended with `--simulate`); 191 plain models and 10000 random
  modules, 0 differ.
- `make coverage`: 89.52% of regions (floor 89%).
- `make tla-oracle`: Manyan and TLC agree on MCByContract (128 states),
  MCLowering (70545) and MCPy (7289); 23/23 planted bugs found.

## 0.15.3

- `tanny check --plain` checks `match`/`case`: value, singleton, capture, OR, sequence and mapping patterns, with guards; class patterns are `unsupported` ([#33](https://github.com/soasme/tanny/issues/33)).

Release checks (GitHub Actions, ubuntu-latest):

- `make check`: 503/503 verdicts as expected; 266 regression cases, 5751
  matrix cases, 1581 shared-value cases, 300 random specifications, 66
  front-end files, and 130 plain models with 1500 random modules agree with
  Python, 0 differ; 23/23 planted bugs found in the TLA+ models.
- `make fuzz RUNS=10000 SEED=31345`: 10000 random specifications, 0 differ
  (1 skipped: a value of type float); 10000 mutants, no crash or internal
  error (140 had no verdict in 60s and ended with `--simulate`); 130 plain
  models and 10000 random modules, 0 differ.
- `make coverage`: 89.73% of regions (floor 89%).
- `make tla-oracle`: Manyan and TLC agree on MCByContract (128 states),
  MCLowering (70545) and MCPy (7289); 23/23 planted bugs found.
- `make bench-check`: 5 measured, 0 worse (two_phase 1.77 s, was 1.78 s;
  counters 1.37 s, was 1.37 s).

## 0.15.2

- `tanny check --plain` checks `@dataclass`: records as values, with `field(default=...)`, `default_factory` and `frozen=True`, and classes with methods as state and actions ([#64](https://github.com/soasme/tanny/issues/64)).

Release checks (GitHub Actions, ubuntu-latest):

- `make check`: 503/503 verdicts as expected; 266 regression cases, 5751
  matrix cases, 1581 shared-value cases, 300 random specifications, 66
  front-end files, and 114 plain models with 1500 random modules agree with
  Python, 0 differ; 23/23 planted bugs found in the TLA+ models.
- `make fuzz RUNS=10000 SEED=31344`: 10000 random specifications, 0 differ
  (1 skipped: a value of type float); 10000 mutants, no crash or internal
  error (150 had no verdict in 60s and ended with `--simulate`); 114 plain
  models and 10000 random modules, 0 differ.
- `make coverage`: 90.36% of regions (floor 89%).
- `make tla-oracle`: Manyan and TLC agree on MCByContract (128 states),
  MCLowering (70545) and MCPy (7289); 23/23 planted bugs found.
- `make bench-check`: 5 measured, 0 worse (two_phase 1.88 s, was 1.89 s;
  counters 1.67 s, was 1.68 s).

## 0.15.1

- `tanny check --plain` checks `Enum` subclasses of the module: their members are values in state, parameters, objects and properties ([#33](https://github.com/soasme/tanny/issues/33)).

Release checks (GitHub Actions, ubuntu-latest):

- `make check`: 503/503 verdicts as expected; 266 regression cases, 5751
  matrix cases, 1581 shared-value cases, 300 random specifications, 66
  front-end files, and 98 plain models with 1500 random modules agree with
  Python, 0 differ; 23/23 planted bugs found in the TLA+ models.
- `make fuzz RUNS=10000 SEED=31343`: 10000 random specifications, 0 differ
  (1 skipped: the Python reference ran out of memory); 10000 mutants, no
  crash or internal error (140 had no verdict in 60s and ended with
  `--simulate`); 98 plain models and 10000 random modules, 0 differ.
- `make coverage`: 90.83% of regions (floor 89%).
- `make tla-oracle`: Manyan and TLC agree on MCByContract (128 states),
  MCLowering (70545) and MCPy (7289); 23/23 planted bugs found.
- `make bench-check`: 5 measured, 0 worse (two_phase 1.36 s, was 1.35 s;
  counters 1.16 s, was 1.15 s).

## 0.15.0

- Fixed: wrong `PASS`: a function, helper or `Pure` method with a keyword-only parameter, `def f(*, x)`, called as `f(1)`, a `TypeError` in Python, had `x` bound to 1. The call is now `unsupported`. **Check again** a module or specification that passed with such a call.
- `tanny check --plain` checks a plain class, with no base but `object`, as a model of its own: what `__init__` sets is its state, its public methods its actions ([#33](https://github.com/soasme/tanny/issues/33)).
- `tanny check --plain` checks a module's objects, `bank = Bank()` of a plain class it defines: their attributes are state, its functions call their methods, and properties read their fields ([#33](https://github.com/soasme/tanny/issues/33)).
- `tanny check --plain` checks properties of the state, `name = always(P)` under `if TYPE_CHECKING:`, with `from tanny import always` there, and of every step where `P` reads `prime(x)`, and properties over time, `eventually` and `leads_to`, with `fair` and `strong_fair` ([#40](https://github.com/soasme/tanny/issues/40)).

Release checks (GitHub Actions, ubuntu-latest):

- `make check`: 503/503 verdicts as expected; 266 regression cases, 5751
  matrix cases, 1581 shared-value cases, 300 random specifications, 66
  front-end files, and 81 plain models with 1500 random modules agree with
  Python, 0 differ; 23/23 planted bugs found in the TLA+ models.
- `make fuzz RUNS=10000 SEED=31342`: 10000 random specifications, 0 differ;
  10000 mutants, no crash or internal error (136 had no verdict in 60s and
  ended with `--simulate`); 81 plain models and 10000 random modules, 0
  differ.
- `make coverage`: 90.87% of regions (floor 89%).
- `make tla-oracle`: Manyan and TLC agree on MCByContract (128 states),
  MCLowering (70545) and MCPy (7289); 23/23 planted bugs found.
- `make bench-check`: 5 measured, 0 worse (two_phase 1.30 s, was 1.34 s;
  counters 1.14 s, was 1.16 s).

## 0.14.2

- Refuse `prime` and `unchanged` in a `Property`, as `Property(lambda s: unchanged(s.x))`, as `level-error`: it was `ERROR internal`. Use `ActionInvariant` for what every step keeps.
- Fixed: wrong `PASS` of `tanny check --plain`, in Tanny 0.14.1: it read what `if TYPE_CHECKING:` and `try: ... except ImportError:` hold as the module's own, so a name Python never binds had a value. A `try` when the module is imported is now `unsupported`, as is a `TYPE_CHECKING` block that holds more than imports. **Check again** a module that `--plain` 0.14.1 passed if it binds a constant or a helper only under `if TYPE_CHECKING:`, or in one branch of `try: ... except ImportError:`: that `PASS` may be wrong.
- `tanny check --plain` checks a function that assigns a module's name without `global`: the name is the function's own, as in Python, and reading it first is an error. It was `unsupported` ([#39](https://github.com/soasme/tanny/issues/39)).

Release checks (GitHub Actions, ubuntu-latest):

- `make check`: 501/501 verdicts as expected; 264 regression cases, 5751
  matrix cases, 1581 shared-value cases, 300 random specifications, 66
  front-end files, and 26 plain models with 1500 random modules agree with
  Python, 0 differ; 23/23 planted bugs found in the TLA+ models.
- `make fuzz RUNS=10000 SEED=31341`: 10000 random specifications, 0 differ;
  10000 mutants, no crash or internal error (136 had no verdict in 60s and
  ended with `--simulate`); 26 plain models and 10000 random modules, 0
  differ.
- `make coverage`: 90.83% of regions (floor 89%).
- `make tla-oracle`: Manyan and TLC agree on MCByContract (128 states),
  MCLowering (70545) and MCPy (7289); 23/23 planted bugs found.
- `make bench-check`: 5 measured, 0 worse (two_phase 1.64 s, was 1.64 s;
  counters 1.26 s, was 1.27 s).

## 0.14.1

- Add `tanny check --plain`, experimental: check a Python module that imports nothing from Temporal Typing. Its values that can change are the state, its functions that use them the actions, and a reachable `assert` that fails, or a `raise`, is a `FAIL` with the calls that lead to it ([#33](https://github.com/soasme/tanny/issues/33)).
- Refuse a temporal operator inside `prime`, as `prime(eventually(...))`, as `level-error`: it was `ERROR internal`.

Release checks (GitHub Actions, ubuntu-latest):

- `make check`: 495/495 verdicts as expected; 254 regression cases, 5751
  matrix cases, 1581 shared-value cases, 300 random specifications, 66
  front-end files, and 20 plain models with 1500 random modules agree with
  Python, 0 differ; 22/22 planted bugs found in the TLA+ models.
- `make fuzz RUNS=10000 SEED=31339`: 10000 random specifications, 0 differ;
  10000 mutants, no crash or internal error (149 had no verdict in 60s and
  ended with `--simulate`); 20 plain models and 10000 random modules, 0
  differ.
- `make coverage`: 90.89% of regions (floor 89%).
- `make tla-oracle`: Manyan and TLC agree on MCByContract (128 states),
  MCLowering (70545) and MCPy (7214); 22/22 planted bugs found.
- `make bench-check`: 5 measured, 0 worse (two_phase 2.50 s, was 2.51 s;
  counters 2.16 s, was 2.16 s).

## 0.14.0

- Fixed: wrong `PASS` in Python when two names share a list, set or dict, as two attributes do, in Tanny 0.13.0. Such code is now `unsupported`: keeping a second reference to one that is changed in place, and changing what a loop iterates over. Store a copy, as `list(self.xs)`. Behaviour change: `x[k] += ...` of a list, set or dict is refused too, though Tanny 0.13.0 checked it rightly where nothing shares the item; write `x[k] = x[k] + ...`.
- TypeScript files had the same fault, in the front-end of temporal-typing 0.13.0 ([temporal-typing#15](https://github.com/soasme/temporal-typing/issues/15)). It is fixed in temporal-typing 0.13.1: upgrade to it.
- Move to Manyan 0.35.2, from 0.29.2 in Tanny 0.13.0. It links `manyan` and `manyan-sys` 0.35.2 exactly, and not a later one, as the libraries of 0.36.x and 0.38.0 check some models up to 6 times slower ([manyan#1697](https://github.com/soasme/manyan/issues/1697)). The verdicts and state counts of the pinned suite's examples and `tests/regress` are those of Tanny 0.13.0.
- Fix a declaration in the TLA⁺ prelude of Temporal IR documents, TypeScript's among them, that SANY rejects.
- `tanny check --simulate`, `--depth`, `--seed` and `--itf` are no longer experimental.
- Add `tanny check --timeout` and `--memory`, experimental: a model stopped at a limit is `ERROR timeout` or `ERROR memory`, with no verdict.

Release checks (GitHub Actions, ubuntu-latest):

- `make check`: 494/494 verdicts as expected; 253 regression cases, 5751
  matrix cases, 1581 shared-value cases, 300 random specifications and 66
  front-end files agree with Python, 0 differ; 22/22 planted bugs found in
  the TLA+ models.
- `make fuzz RUNS=10000 SEED=20261302`: 10000 random specifications, 0
  differ; 10000 mutants, no crash or internal error. 139 mutants had no
  verdict in 60s and ended with `--simulate`, as one that lost a bound does.
- `make coverage`: 90.82% of regions (floor 89%).
- `make tla-oracle`: Manyan and TLC agree on MCByContract (128 states),
  MCLowering (70545) and MCPy (7214); 22/22 planted bugs found.
- `make bench-check`: 5 measured, 0 worse (two_phase 1.88 s, was 1.79 s;
  counters 1.68 s, was 1.50 s).

## 0.13.0

- Add `tanny check --inductive`: check that the invariants are inductive within the model's domains, instead of checking the reachable states. A step from a state of the domains where the invariants hold that breaks one is `FAIL induction`, with that step as its trace.
- Add `tanny lsp`, an experimental language server (LSP 3.17 over stdio) that shows the front-end's diagnostics of each Python file as it is edited. It checks no model.
- Give a `FAIL`'s failed clause and each step's action their `file:line`, in the text output and as `at` in `--json` and the MCP `check` tool.
- Read the defaults of `paths`, `--root` and `--workers` from `[tool.tanny]` in the nearest `pyproject.toml`. The command line overrides them.
- Give each command's exit codes in its `--help` and in the manual's Exit Codes: 0 when it finds nothing, 1 when it finds something, 2 when it cannot do what it was asked. `tanny mcp` exits 2, not 1, when it cannot write a response.
- Mark experimental commands and flags `[experimental]` in `--help` and list them in the manual's Stability: `--simulate`, `--depth`, `--seed`, `--itf`, `--trace`, `--inductive`, `tanny mutate` and `tanny lsp`.
- Refuse code that runs at import and changes what a module declares, as `unsupported`: a decorator that replaces an action, `Account.withdraw = f`, a def under a top-level `if`, `__setattr__`, `__eq__`, a metaclass, `@dataclass(frozen=True)` and more. Tanny read the source as written and could give a wrong `PASS`.
- Call the module's own function where it binds a builtin's name, as `def max(...)`, as Python does; refuse `max = min` and like rebindings as `unsupported`. Tanny called the builtin and could give a wrong `PASS`.
- Refuse a Temporal IR model that names an action, invariant or property its specification does not have, or gives no domain for a parameter. Tanny checked nothing of it and gave `PASS`.
- Refuse a class decorator whose name the module binds again below it, as Temporal Typing's front-end does. Tanny read `@spec` there as the library's.
- Give a `FAIL`'s steps in `check --json` their trace version, `"temporal_trace": 0`. `check --trace` gives `ERROR bad-trace` for a trace of another version.
- Name the clause that fails where a `Property` of `and` with no temporal operator fails, or a refinement's abstract initial state of two or more variables: it was `ERROR internal`, in Tanny 0.12.0 too.
- Refuse an `Init` clause that mentions a variable without saying what it starts as, as `s.x >= 0`, as `unsupported`, naming the variable: it was `ERROR internal`.
- Refuse a call whose argument is not of its parameter's declared type, as `count(self.n)` to a `str` parameter, as `unsupported`: it was `ERROR internal`.
- Take a member added by `add`, `update`, `append` or `extend` as an item assigned by subscript: a local's type grows by it, and a state variable's member must be of its declared type. `seen.add(None)` on a local set of ints, then `sorted(seen)`, was `ERROR internal`; `self.xs.append(None)` on a `list[int]` gave `PASS`. Both are now `unsupported`.
- Refuse a type that names itself through an alias, as `int = State[int]` then a field `State[int]`, as `unsupported`: Tanny never returned.
- Check with Manyan 0.29.2. Manyan 0.26.0 to 0.29.1 could keep the value of a filter that reads the state from the first state, and Tanny gave a wrong `PASS` to a contract whose filter reads a parameter.
- Check against Temporal Typing 0.13.0, and print its agent skill in `tanny skill`.
- Document what a `PASS` trusts, part by part, in `docs/trust.md`, and each way the red team found to hide a bug behind a `PASS`, with what names it, in `docs/testing.md`.
- Check Tanny's verdicts against TLC each night, on the examples, the regressions and random specifications.

Release checks (an M2 Mac with 8 GB, but coverage on racknerd, x86_64 Linux, 4 cores):

- `make check`: 483/483 verdicts as expected; 242 regression cases, 5751
  matrix cases, 300 random specifications and 66 front-end files agree
  with Python, 0 differ; 22/22 planted bugs found in the TLA+ models.
- `make fuzz RUNS=10000 SEED=20261223`: 10000 random specifications, 0
  differ; 10000 mutants, no internal error, 2 timeouts, each of a model the
  mutant made unbounded or huge (`+= 1` made `+= -1`; a countdown from 2
  made one from 10^9). Seeds 20261217 to 20261222 first found the internal
  errors and the hang above, now regressions, and a step off a `--trace`
  refused as `unsupported`, which the fuzzer now takes as a refusal.
- `make coverage` (at d9ae728): 90.77% of regions (floor 89%).
- `make tla-oracle`: Manyan and TLC agree on MCByContract (128 states),
  MCLowering (70545) and MCPy (7214); 22/22 planted bugs found.
- `make bench-check`: 5 measured, 0 worse (two_phase 1.23 s, was 1.49 s;
  counters 1.08 s, was 1.15 s).

## 0.12.0

- Add `tanny check --trace FILE`: check that a trace of the implementation, the states it logged as it ran, is a behavior of each model, as MongoDB, Azure CCF and etcd check their systems' logs against their specs. The trace is ndJSON or a JSON array of states, each some of the variables' values in Temporal IR, as a `FAIL`'s `steps` give them. `PASS` where the model has such a behavior; else `FAIL` of kind `trace`, with the model's behavior of the trace's longest prefix and the state no step reaches; `ERROR bad-trace` for a trace Tanny cannot read, or a value of the wrong type. The MCP `check` tool takes `trace` too. Needs Manyan 0.26.0, which reads a trace's model values inside a dict or set.
- Read a module's statements under `if TYPE_CHECKING:`, and in a `try` whose `except ImportError:` stands in for its imports, as a type checker does: a library that keeps temporal_typing optional imports it so, and its models were not found, with nothing printed and exit 0 (#8).
- Translate a primed bool tested for its truth in an action, `prime(s.on)` or `not prime(s.on)`, as `v_on' = TRUE` or `= FALSE`: it was `ERROR internal`, TLC not assigning the variable (#9). A Temporal IR document's too.

## 0.11.0

- Add `tanny check --itf DIR`: write each `FAIL`'s trace to `DIR/<file>.<model>.itf.json` in ITF, the trace format of Apalache and Quint, which the `itf` crate and the ITF trace viewer read. Each state also holds Quint's `mbt::actionTaken` and `mbt::nondetPicks`, for a model-based test to drive the implementation by; a lasso's `back to state N` is its `loop`.
- Declare in the module a model value only an action's body names, as `Proc('p1')` assigned in a body: such a model was `ERROR internal`, Manyan refusing the translation, in Tanny 0.10.0 and older.
- Check against Temporal Typing 0.12.1, whose front-end loads on Node 22.0 to 22.14 again.

## 0.10.0

- Add `tanny check --simulate N`: check N random behaviors of `--depth` steps (100) instead of every state, for a model too large to check whole. A violation is a `FAIL` with the behavior that met it as its trace; none found is `INCONCLUSIVE`, not a `PASS`, and names the behaviors, steps and seed. `--seed` repeats a run. Temporal properties and covers are not checked, and the verdict says so; a contract calls are taken by is checked whole first. The MCP `check` tool takes `simulate`, `depth` and `seed`.
- Check against Temporal Typing 0.12.0, whose `npx temporal-typing replay` runs a TypeScript counterexample from `tanny check --json` on the code, and print its agent skill in `tanny skill`. Build on Manyan 0.24.0.

## 0.9.0

- Take a call from an action's body to a function of another module that has `Requires` or `Ensures`, whose body Tanny cannot translate, by its contract, trusted: the verdict warns `unread-body` and `checked.trusted` names it. A call to a function of a module Tanny does not read, as `json.loads`, is taken by the contract a function marked `Opaque(json.loads)` gives it. Another module's function may be called as `m.f` after `import m`.
- Name in `tanny diff` an action whose body is edited (`changes action withdraw`), and a helper, module constant or `Pure` operator edited once, as `changes helper specs.limits.room`, rather than on each clause that reads it. A clause renamed and edited is named changed, with its new name, not dropped. Each report's `checked.digests` gives the version of its digests: against a report of Tanny 0.8.0 or older, `tanny diff` compares no clause and says so on stderr.
- Mutate in `tanny mutate` the bodies of the functions actions call, transitively, and of the functions `by_contract` takes calls by; not a trusted function, whose body is never read. Mutate a Temporal IR document, or a TypeScript file read as one, in its IR, each mutant checked as `tanny check` checks the document.
- Time `make bench-check` against the last release, built alike and run in turn, so a machine busy with other work does not flag a slowdown.
- Check against Temporal Typing 0.11.0, whose `Opaque(f)` gives a function of a module no checker reads a contract.

## 0.8.0

- Add `tanny mutate PATH`: plant small bugs in each Python action's body (a literal moved by one, an operator swapped, a condition negated, a statement deleted, a return value changed), check each mutant in its own process, and list each one the specification still passes. A survivor whose PASS stops another action says so, as `survives, but never taken: pop`. `--json` writes `docs/schemas/mutate.v1.json`; the MCP server has a `mutate` tool. It exits 1 where a mutant survives.
- Record in each PASS's `checked` whether it checks deadlock, each clause it checks, action it takes and contract it takes calls by, with a SHA-256 of the clause (Python's syntax tree, or the IR's canonical JSON) and of the module constants, functions and `Pure` operators it reads, and each constant's value. Layout and comments do not change a digest.
- Name in `tanny diff` a clause dropped or changed, a `Requires` or parameter's `Where` added, a helper or constant a clause reads changed (`N = 3` made `N = 30`; `changes constant cap`), an action no longer taken, and deadlock no longer checked, so a PASS whose specification was weakened says so. A clause renamed, a function no longer called, and the domains of an action no longer taken name nothing. A report of Tanny 0.7.0 or older names no clause.
- Type a loop's locals by every type its turns assign them: `changed = 1` in a `while changed:` loop gave `ERROR internal`, and Tanny 0.7.0 has it too. The truth of a local that holds a bool or an int is refused as `unsupported`.
- Check against Temporal Typing 0.10.1, whose bounded queue example now covers a full ring buffer, and print its agent skill, which names `tanny mutate`, in `tanny skill`. The Python package needs `temporal-typing>=0.10.0`, the first with `Cover`, `Opaque` and `by_contract`.

Release checks (racknerd, x86_64 Linux, 4 cores):

- `make check`: 446/446 verdicts as expected; 215 regression models, 5751
  matrix cases, 300 random specifications and 58 front-end files agree
  with Python, 0 differ; 22/22 planted bugs found in the TLA+ models.
- `make fuzz RUNS=10000 SEED=20261211`: 10000 random specifications, 0
  differ; 10000 mutants, no internal error, 4 timeouts, each of a model the
  mutant made unbounded (the `raise` that ended it deleted, twice; the index
  that ended it removed; and `x -= 1` made `x -= -1`).
- `make coverage`: 90.23% of regions (floor 89%).
- `make tla-oracle`: Manyan and TLC agree on MCByContract (128 states),
  MCLowering (70545) and MCPy (7214); 22/22 planted bugs found.
- `make bench-check`: `limits.py` flagged at 0.51 s while another job held
  two of the four cores. Built alike and run in turn beside it, Tanny 0.7.0
  and 0.8.0 take the same time: counters 2.86 to 2.98 s and 2.90 to 3.06 s,
  two_phase 4.20 to 4.35 s and 4.19 to 4.31 s, `limits.py` read in 0.41 to
  0.45 s and 0.43 to 0.47 s.

## 0.7.0

- Check a `Cover` clause: a model whose search completes with no other failure, and reaches no state the constraints keep that satisfies it, is `FAIL cover`.
- Take a call in an action's body by its contract where `Model(by_contract=[f])` asks, after `f`'s own contract passes: each result its postconditions allow is a step. A call whose precondition is false is `FAIL precondition`, and one no result satisfies is `FAIL contract`. A call in a loop or comprehension is refused as `unsupported`.
- Take each call to an `Opaque()` function by its contract, without reading its body: a PASS that rests on it lists it in `checked.trusted`, and `tanny diff` names a model that trusts one it did not.
- Read `Cover`, `by_contract` and opaque functions in Temporal IR documents, as TypeScript's front-end writes them.
- Warn `never-run` where a PASS leaves a line of a Python action's body that no reachable state runs, list those lines in `checked.unreached`, and name new ones in `tanny diff`.
- Give a Python model's counterexample in `tanny check --json` as Temporal IR values, in `steps`, as an IR model's, so `python -m temporal_typing replay` can run it on the code.
- Add `diff` to the GitHub Action: on a pull request, check its base too and comment what `tanny diff` names, in one comment updated in place; `fail-on-diff` fails the step on it.
- Refuse `prime` or `unchanged` inside `prime` or `unchanged` as `level-error`, as Python does: `unchanged(s.x, unchanged(s.x))` gave `ERROR internal`, and `prime(prime(s.n)) == 0` a PASS read as `prime(s.n) == 0`.
- Run `make coverage` with rustup's llvm-tools where they are installed.
- Check against Temporal Typing 0.10.0, and print its agent skill in `tanny skill`.

Release checks (racknerd, x86_64 Linux, 4 cores):

- `make check`: 442/442 verdicts as expected; 211 regression models, 5751
  matrix cases, 300 random specifications and 58 front-end files agree
  with Python, 0 differ; 22/22 planted bugs found in the TLA+ models.
- `make fuzz RUNS=10000 SEED=20261212`: 10000 random specifications, 0
  differ; 10000 mutants, no internal error, 5 timeouts, each of a model the
  mutant made unbounded or huge (the index that ended it removed, twice;
  the `Requires`, and the `raise`, that bounded it dropped; and a step of
  10^9). The seed first found the internal error above, now a regression.
- `make coverage`: 89.92% of regions (floor 89%).
- `make tla-oracle`: TLC 1.7.4; Manyan and TLC agree on MCByContract (128
  states, new), MCLowering (70545) and MCPy (7214); 22/22 planted bugs
  found.
- `make bench-check`: 0 worse before the fix above (counters 3.02 s,
  two_phase 4.20 s, `limits.py` read in 0.40 s). After it, `limits.py` was
  flagged at 0.56 s while another job held two of the four cores, and
  Tanny 0.6.0 read it in 0.51 to 0.54 s beside it. Built alike, counters
  takes about 10% longer than 0.6.0 (3.0 s, was 2.7 s), the cost of
  marking each line for `never-run`.

## 0.6.0

- Give each PASS in `tanny check --json` what it checked, under `checked`: the states, each domain's values, whether a state constraint bounded it, and its symmetry.
- Add `tanny diff BASE HEAD`: name each model that a later `check --json` report checks less than an earlier one, as a PASS no longer given, a domain that lost values, or a new state constraint or symmetry. It exits 1 where it names one.
- Add `tanny skill [FILE]`: print the agent skill of the Temporal Typing release Tanny checks against, or a file it links to, so an agent reads the one that matches its tools.
- Say what to write instead where a body refuses chained assignment, `for` or `while` with `else`, `try`, `match`, `global`, a nested `def`, a float, `~`, or a slice with a step.
- Refuse a value stored at a key or index of a state variable that is not of its items' type, as `unsupported`, and give a local's items the type of what is stored, where `self.nested[1] = 1` gave `ERROR internal`.
- Refuse a list looked up in an empty set or dict as `unsupported`, as Python cannot hash it; a test now fails if that refusal is lost.
- Add `make guards`: switch off each refusal that keeps a construct from a meaning not Python's, one at a time in a worktree, and require a test to find it.
- Check against Temporal Typing 0.9.0.

Release checks (racknerd, x86_64 Linux, 4 cores):

- `make check`: 405/405 verdicts as expected; 193 regression models (43
  files) and 300 random specifications agree with Python, 0 differ.
- `make fuzz RUNS=10000 SEED=20261209`: 10000 random specifications, 0
  differ; 10000 mutants, no internal error, 3 timeouts, each of a model the
  mutant made unbounded (an invariant made an init, and `+= 1` made
  `+= -1`, twice). The seed first found the internal error above, now a
  regression.
- `make tla-oracle`: TLC 1.7.4; Manyan and TLC agree on MCLowering (70545
  states) and MCPy (7214); 19/19 planted bugs found.
- `make coverage`: 89.40% of regions (floor 89%).
- `make bench-check`: 0 worse (two_phase 4.17 s, was 3.75 s; counters
  2.56 s; `limits.py` read in 0.38 s).

## 0.5.1

- Call a helper of no parameters by its name alone, as TLA⁺ does, where `limit()` gave `ERROR internal` (#7).
- Give a parameter that a body assigns the value assigned to it, in a helper, a `Pure` method or an action, where the body went on reading the argument and the model was wrong with no word of it (#5).
- Refuse a call to a helper with a `float` parameter as `unsupported`, naming the parameter, where Tanny left the parameter out and the call was `bad-arity` with the wrong count (#4).
- Name the action and the variable where an action predicate primes a variable on some of its paths only, where Manyan's "not completely specified" gave `ERROR internal` (#6).
- Read a class that a model names as a specification where nothing read it as one before, as when the name `spec` is bound again below it, where Tanny panicked.

Release checks (racknerd, x86_64 Linux, 4 cores):

- `make check`: 399/399 verdicts as expected; 187 regression models (42
  files) and 300 random specifications agree with Python, 0 differ.
- `make fuzz RUNS=10000 SEED=20261207`: 10000 random specifications, 0
  differ; 10000 mutants, no internal error, 3 timeouts, each of a model the
  mutant made unbounded by removing what ended it (an index past the end,
  twice, and `x += 1` made `x += -1`). The seed first found the panic
  above, now a regression.
- `make tla-oracle`: TLC 1.7.4; Manyan and TLC agree on MCLowering (70545
  states) and MCPy (7214); 19/19 planted bugs found.
- `make coverage`: 89.46% of regions (floor 89%).
- `make bench-check`: 0 worse (two_phase 4.19 s, was 3.75 s; counters
  2.57 s; `limits.py` read in 0.38 s).

## 0.5.0

- Check TypeScript specifications: `tanny check` and `tanny translate` read a `.ts` file, and a directory gives its `.ts` files that import from `temporal-typing`. Tanny reads each with Temporal Typing's TypeScript front-end: `npm install temporal-typing` in the project, or name its command in `TANNY_TYPESCRIPT`.
- Check Temporal IR documents: `tanny check` and `tanny translate` read the `.json` model that any language's front-end writes.
- Give an IR model's counterexample as IR values in `tanny check --json`, for a front-end to replay.
- Warn `never-taken` where a model passes with an action that no reachable state enables, and name the action. The check's own run finds them.
- Give a `Property` with no temporal operator Python's truth, where a value that is not a bool gave `ERROR internal`.
- Give a model whose init negates a boolean its initial states, where Manyan rejected the translation.
- Name the action of a runtime failure in a state that holds an empty list a step made.
- Publish the `tanny-ir` crate on crates.io.
- Check with Manyan 0.21.0.
- Install with `cargo install`, and trust the Homebrew tap first, as Homebrew 7 requires.

Release checks (racknerd, x86_64 Linux, 4 cores):

- `make check`: 387/387 verdicts as expected; 175 regression models (37
  files) and 300 random specifications agree with Python, 0 differ.
- `make fuzz RUNS=10000 SEED=20261206`: 10000 random specifications, 0
  differ; 10000 mutants, no internal error, 8 timeouts, each of a model the
  mutant made unbounded by removing what ended it (a failing division or
  index, `x -= 1`, a bound's check), as Tanny's code before 0.5.0's last
  change times out on them too. Seed 20261205 found the `Property` bug
  above, now a regression.
- `make tla-oracle`: TLC 1.7.4, downloaded by its pin; Manyan and TLC agree
  on MCLowering (70545 states) and MCPy (7214); 19/19 planted bugs found.
- `make coverage`: 89.40% of regions (floor 89%), with the IR documents,
  TypeScript specifications and the tests of the `tanny` command now run.
- `make bench-check`: 0 worse (two_phase 3.99 s, was 3.75 s; counters
  2.49 s; `limits.py` read in 0.38 s).

## 0.4.0

- Add `tanny mcp`, a Model Context Protocol server (2025-06-18) with `check` and `translate` tools that return the `--json` reports.
- Version the `--json` reports (`schema_version: 1`) and publish their JSON Schemas in `docs/schemas/`.
- Publish Windows `x86_64` wheels, built with MinGW-w64. On Windows a check runs with one worker.
- Install with Homebrew from the tanny tap, with the pre-commit hook from `tanny-pre-commit`, or in CI with the `soasme/tanny` GitHub Action.
- Publish the `tanny`, `tanny-cli`, `tanny-frontend` and `tanny-translate` crates on crates.io.
- Call a helper function imported from another module from a predicate or a body (#1).
- Report a helper's refused body at its own line, not as an internal Manyan error (#2).
- Call a `Pure` method from an action body (#3).
- Refuse a stored value whose elements are not of the declared type, where it is stored, instead of an internal Manyan error.
- Use Manyan 0.20.5. Liveness now evaluates every condition on every state, as TLC does, so checks with properties are slower (`bench/two_phase.py` 1.58 s to 3.80 s).
- Publish the docs at tanny.julin.ai, with `llms.txt`, `llms-full.txt` and links to Temporal Typing and Manyan.

Release checks (racknerd, x86_64 Linux, 4 cores):

- `make check`: 385/385 verdicts as expected; 173 regression models (36
  files) and 300 random specifications agree with Python, 0 differ.
- `make fuzz RUNS=10000 SEED=20261203`: 10000 random specifications, 0
  differ; 10000 mutants, no internal error, 3 timeouts, each of a model the
  mutant made unbounded or large (`cap = 1000000000`, `x += -1`, an
  unbounded `k: int`). The seed found the element type bug above, now a
  regression.
- `make tla-oracle`: Manyan and TLC agree on MCLowering (70545 states)
  and MCPy (7214); 19/19 planted bugs found.
- `make coverage`: 90.23% of lines (floor 89%).
- `make bench`: re-measured on racknerd, now the reference machine
  (counters 2.49 s, two_phase 3.75 s, `limits.py` read in 0.38 s).

## 0.3.0

- Pass all 177 new Python conformance tests mirroring Manyan's tests/spec suite (`temporal-typing` 0.7.0).
- Enforce constant level in `Assume` clauses and reject `weak_fairness`/`strong_fairness` outside `Fairness`.
- Report the failing `Assume` clause name on assumption failures, and stop blaming the preceding action for runtime errors in invariants or constraints.
- Emit unselected action definitions for `enabled(...)`, preserve primes on `prime(enabled(...))`, enumerate `prime(s.x) in (...)`, and keep property names for `always(False)`.
- Implement `choose`, `enumerate`, `zip`, multi-`for` comprehensions, `(k, v)` dict comprehensions, and string `+` / `len(str)`.
- Match `temporal-typing`'s front-end across all models, errors, compiler syntax errors, undefined-name order, and `symmetry-dropped` locations.
- Support WebAssembly execution in the browser (`javascript/`), `tanny translate --json`, and `unread` diagnostics in `tanny check --json`.

## 0.2.0

- temporal-typing 0.6.0, and Manyan 0.20.1 (the `manyan-sys` bindings
  take its new `messages_as_errors` option).
- Verdicts are Python's in 21 cases that tanny 0.1.0 got wrong, 9 of
  them a PASS where Python fails. Among them: `**`, `bool` mixed with
  `int`, tuple unpacking, aliasing of collections, defaults from
  `field()`, names TLA⁺ reserves, and a `while` loop that does not stop.
- Module constants (`N = 3`), and swaps such as `a[i], a[j] = a[j], a[i]`.
- `s.x in range(...)` in an `Init` clause is enumerated.
- A specification with no state variable is checked, as Python has it.
- An `or` in a guard or a body reads its right side only when its left
  is false, as Python's does.
- A class or function defined twice is its last definition, as Python
  binds it.
- `dict.get` gives its value's type or its default's; `eventually(1)`,
  as any temporal operand, is tested for truth.
- Refused, where 0.1.0 gave an internal error or a PASS: values Python
  cannot order or add, a value stored or returned that is not of its
  declared type, a bool stored as an int, a body that falls off its end
  where a result is declared, `prime`, `unchanged` and `enabled` outside a
  predicate, and an integer past what TLA⁺ holds.
- A refinement whose initial state the abstract specification does not
  allow is FAIL refinement init.
- The front-end reads `limits.py` 400 times faster.
- A harness (`docs/testing.md`): regressions and random specifications
  checked against CPython, TLA⁺ models of the lowering and of `Py.tla`
  with planted bugs, and a benchmark gate (`docs/benchmark.md`).

Release checks:

- `make check`: 87/87 verdicts as expected; 51 regressions and 300 random
  specifications agree with Python; 14/14 planted bugs found.
- `make fuzz RUNS=3000 SEED=35`: 3000 random specifications, 0 differ;
  3000 mutants, no internal error, 70 timeouts, each of a model built
  unbounded or large (`duplicate/`, `imports/`, `limit = 10**9`). Seeds 31
  to 34 found the bugs above, each now a regression.
- `make tla-oracle`: Manyan and TLC agree on MCLowering (70545 states)
  and MCPy (7110); 14/14 planted bugs found.
- `make bench-check`: 5 measured, 0 worse (counters 0.91 s, two_phase
  0.60 s, `limits.py` read in 0.17 s).

## 0.1.0

- `tanny check`: a verdict for each model of temporal-typing 0.5.0, checked
  by Manyan 0.19.1 in process.
- `tanny translate`: the TLA⁺ a model is checked as.
- The `manyan` and `manyan-sys` crates: Manyan from Rust.

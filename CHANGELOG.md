# Changelog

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

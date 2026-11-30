# Testing

tanny's claim is checker.md's rule: a verdict is Python's meaning of the
model, and never a PASS for a check it did not make. Each layer below checks
that claim against something tanny does not share code with.

| layer | run | what it checks tanny against |
| --- | --- | --- |
| conformance | `make conformance` | the verdicts temporal-typing's suite states, and tanny's own regressions |
| oracle | `make oracle` | Python itself: `tests/reference.py` runs each model's code in CPython |
| fuzz | `make fuzz RUNS=5000 SEED=n` | the oracle on random specifications, and mutants that must not crash |
| TLA⁺ models | `make tla`, `make tla-oracle` | models of tanny's logic, with bugs planted that each must catch |
| benchmark | `make bench`, `make bench-check` | its own last report, with TLC counting the states |

`make check` runs lint, tests, conformance, oracle and `tla`: about two
minutes. It must pass before a push or a release.

## Conformance

`scripts/conformance.py` checks each file's `Expected:` docstring:
`name: PASS`, `name: FAIL kind name` or `name: ERROR code`. The suite's
files are temporal-typing's (`tests/temporal-typing`, a submodule at a
release); `tests/regress/` are tanny's, one model a fixed bug. A verdict the
suite does not expect is tanny's bug, unless `KNOWN` lists it with why.

## Oracle

`tests/reference.py FILE MODEL` checks a model by running it: it imports
the file, reads the model with temporal-typing's front-end, and explores
the states breadth-first in CPython, with TLC's meaning of a `.cfg`
(each rule measured against TLC 1.8.0: a state outside the constraint is
checked, not explored; a raise disables the step). What it skips (a
property, fairness, refinement, symmetry, more than 20000 states) it says.

`tests/fuzz.py` compares tanny with it:

- `diff`: random specifications from `tests/generate.py`, typed, with
  bodies of every statement tanny takes. tanny and Python must agree: a PASS
  on as many states, a FAIL of the kind, name and trace length the
  reference finds first. tanny may refuse (an ERROR a user can read), never
  give an internal error or another verdict.
- `replay FILE...`: the same, for each model of saved files: what
  `make oracle` does for `tests/regress`.
- `crash`: mutants of the suite's files; tanny exits 0, 1 or 2 within 60s,
  with no internal error.
- `frontend`: tanny's diagnostics against temporal-typing's front-end, by
  line and code. The two differ (see below); this mode measures by how much.

A case that differs is saved to `.obj/fuzz/`, with why, for `replay`.

## TLA⁺ models

`tests/tla/` holds what tanny's translation rests on, as TLA⁺:

- `Lowering.tla`: how `body.rs` lowers a body (a block threads a record,
  a loop is a recursive helper, `break`, `continue`, `return`, `raise` and
  `assert` set its `o`), against a machine running the same statements one
  at a time, as Python does. `MCLowering` checks every body of its shapes
  from every start: 70545 cases.
- `MCPy.tla`, written by `py_cases.py`: Py.tla's 33 operators against the
  7110 values CPython gives them.

`check.py` checks both with Manyan (and TLC, for `tla-oracle`: the same
states), then plants 14 bugs, each a line of a model or of Py.tla, and each
must be found. A new rule of the lowering or a new Py.tla operator goes in
a model, with a mutant that breaks it.

## Benchmark

`bench/*.py` are models heavy enough to time, each with its `Expected:`
verdict; `bench/run.py` times them and the front-end reading
`limits.py`, built to be slow. `docs/benchmark.md` is the last report.
TLC checks each of tanny's translations and must count the same states.

## When a layer fails

- **A verdict differs from the suite.** Find whose meaning is Python's:
  `tests/reference.py` on the model, and semantics.md. If tanny's, fix
  tanny; if the suite's, list it in `KNOWN` with the section that says so.
- **The oracle differs.** `replay` the saved case; shrink it to the
  construct; fix the translation, or the reference if it is the one wrong
  (it has been: list defaults, a progress line read as a count). Then add
  the shrunk case to `tests/regress/` with its `Expected:` verdict.
- **An internal error.** Always tanny's bug: Manyan refused what tanny
  wrote. `tanny translate FILE MODEL` gives the TLA⁺.
- **A mutant is not found.** The model no longer covers that rule: widen
  its shapes or its domains.
- **The benchmark is slower.** Measure again on an idle machine; then bisect
  (`git stash`, `make bench-check`). A slower release is the user's call.

## Known gaps

- The front-end is a port of temporal-typing's, and its diagnostics differ
  on about half the fuzzed files (`fuzz.py frontend`): mostly which of two
  diagnostics comes first, and constructs tanny refuses that the reference
  reads. A refusal is an ERROR, never a wrong verdict.
- TLA⁺ tells a bool from an integer, and bounds its integers; Python does
  neither. A bool stored where an int is declared, and an integer past
  Manyan's range, are refused.
- A while loop is followed for `Turns` (1000) turns, then reported.
- Manyan (0.19.1 and 0.20.1) slows by a thousand times on nested loops
  past 64 calls (`docs/upstream/manyan-cliff.md`, soasme/manyan#43).

# What a PASS Trusts

A PASS says that each state the model reaches satisfies what the
specification states, with the meaning of its language, Python's or
TypeScript's. A user who acts on it trusts
each part the verdict passes through. This page lists those parts, file by
file, what checks each part independently, and what no check covers.
Independently means with code that Tanny does not share: CPython,
Temporal Typing's front-end, TLC, or verdicts that a person wrote.
[Testing](testing.md) tells how to run each check and what to do when it
fails.

A Python model passes through:

```text
file.py → ruff_python_parser → tanny-frontend → tanny-translate + Py.tla → Manyan → tanny (check.rs) → PASS
```

A TypeScript file passes through Temporal Typing's TypeScript front-end
(run with node, which reads the file with TypeScript's compiler and writes a
Temporal IR document), `tanny-ir` with `Ir.tla`, Manyan, and `tanny`. A
Temporal IR document skips the front-end. Most checks below read Python
files only: [TypeScript](#typescript) says which reach a TypeScript file.

```text
file.ts → temporal-typing --ir → Temporal IR → tanny-ir + Ir.tla → Manyan → tanny (check.rs) → PASS
```

## The checks

| check | when it runs | what it compares Tanny with |
| --- | --- | --- |
| conformance | `make check`, CI on each push | the verdicts that the suite's files and `tests/regress/` state |
| oracle | `make check` | CPython: `tests/reference.py` runs the model; Temporal Typing's front-end reads it. `replay` of `tests/regress/`, `matrix`, `diff` of 300 random specifications (seed 1), `frontend` of the suite's files |
| fuzz | before a release: `make fuzz RUNS=10000` with a new seed | the oracle's `diff` on random specifications; `crash` only finds a crash or an internal error |
| guards | by hand, now and then | conformance and the oracle, with each refusal of `tests/guards.py` switched off |
| TLA⁺ models | `make check` with Manyan; `make tla-oracle` with TLC, before a release | `tests/tla/`: models of the lowering, of a call by its contract, and Py.tla against CPython's values, each with planted bugs |
| TLC | `make tlc-diff`, each night in CI | TLC on `tanny translate`'s TLA⁺ of the examples, the regressions and 300 random specifications |
| benchmark | `make bench` | TLC counts the states of each PASS in `bench/` |
| react | `make check` | real React 18.3.1 and 19.3.1 in jsdom: `tests/react_reference.mjs` clicks each TSX button of `tests/react` and random ones, and the count shown must be the count Tanny says the click commits |
| Tanny's tests | `make check` | outputs that a person wrote, in `crates/tanny/tests` and `#[test]`s |
| WebAssembly | CI on each push | Tanny's own binary: the same code, built for another machine |

`make coverage`, before a release, shows which code the checks run. It
compares nothing.

## Parsing: `ruff_python_parser`

Ruff's parser (crates.io, 0.0.23) gives the syntax tree of each file. It
also finds syntax errors, and `syntax.rs` takes the semantic ones from
Ruff's `SemanticSyntaxChecker`.

- **Checked by:** the oracle, indirectly. The reference runs the same
  file in CPython, which parses it again, so a tree that misreads an
  expression the generator writes gives another verdict. `frontend`
  compares the models that Tanny refuses with the models that Temporal
  Typing's front-end refuses, which reads with CPython's `ast`.
- **Not checked:** syntax that no suite file, regression or random
  specification has.

## TypeScript

A PASS of a TypeScript file trusts TypeScript's compiler and Temporal
Typing's TypeScript front-end to read the file as its meaning in the
IR, and `tanny-ir` to give the IR its meaning in TLA⁺. Of the checks above,
Tanny's tests (`tests/ir.rs`, with the documents of `tests/ir/`) reach
this path on every `make check`, and nothing else does. `make coverage` runs
the suite's TypeScript examples and random TypeScript specifications
(`typescript/fuzz/diff.py`), and ignores the result. Conformance, the oracle, fuzz,
guards, TLC and the TLA⁺ models read Python files only.

- **Checked by:** the tests of Temporal Typing's TypeScript front-end, which
  this page does not cover, for what the front-end writes.
- **Not checked:** what the front-end writes against what TypeScript does
  when it runs the code. No reference runs a TypeScript model. A wrong PASS
  of the front-end, as a decorator that replaces an action
  (`Account.prototype.withdraw = f`) was once, is not caught by Tanny. Tanny
  refuses a document that lacks what it needs, as an ERROR.

## React: `crates/tanny/react`

A PASS of a TSX button (`check --plain`, [react.md](react.md)) trusts
`react_button.mjs`, which reads the component with TypeScript's parser, and
React.tla's modules, which give a click the queue and commit rules of React.
Manyan runs them, as for the rest.

- **Checked by:** `tests/react_reference.mjs`, which runs React 18.3.1 and 19.3.1
  itself, and React.tla's own suite, which compares its models with the same
  two releases. A test holds `crates/tanny/react` equal to the pinned release.
- **Not checked:** another release of React, which Tanny refuses by the
  version in `node_modules/react`; a `react` that `node_modules` names and
  another one runs; a component the reader takes for another than React does
  (it reads the shapes `react.md` lists, and refuses the rest).

## Blood (experimental)

A PASS of a Blood package trusts the Blood compiler to say what the program
means, in the signatures and types it prints and in the IR it lowers each function
to (`crates/tanny/src/blood`), and `tanny-ir` to give the IR its meaning in TLA⁺.
It also trusts the compiler's `nuw` and `nsw`, its proof that an addition or a
subtraction does not wrap. [Checking Blood code](blood.md) says what it reads.

- **Checked by:** `crates/tanny/tests/blood.rs`, which needs the compiler. Its
  `blood test` runs each trace Tanny reports, and the models of the programs of
  `tests/blood` are goldens. `make tlc-diff` with the packages of `tests/blood`
  gives TLC the translation of each: the verdict, the state count and the length of
  the trace agree for each of the 12 programs. Conformance, the oracle, fuzz and the
  TLA⁺ models read Python files only.
- **Not checked:** the compiler's IR against what the program does when it runs,
  beyond those traces. The layout of the state is found by a probe of the compiler's
  IR for each field; a layout that a probe cannot find is an ERROR. Nothing runs a
  PASS in Blood.

## Front-end: `crates/tanny-frontend`

| file | what a PASS trusts it for | checked by |
| --- | --- | --- |
| `lib.rs`, `read.rs` | the files and imports read; each specification, contract and model extracted (variables, actions, clauses, domains, constants, frames); the diagnostics | `frontend` compares the diagnostics and the refused models with Temporal Typing's front-end. The oracle and conformance check what is extracted, end to end |
| `names.rs` | the names each module that Temporal Typing knows has | written from Temporal Typing's front-end by `scripts/names.py`; `frontend` |
| `syntax.rs` | the syntax errors that Python raises at compile time | Ruff's checker; `frontend`; a unit test |
| `undefined.rs` | a name that a module reads and never binds | `frontend`; unit tests |
| `ir.rs` | the types of what is read | the files above |

- **Not checked:** `frontend` on the suite's files is in `make check`. On
  mutants and random files (`--runs N`) it is run by hand
  ([Known gaps](testing.md#known-gaps) gives the last count), and its
  result does not fail `make coverage`. No check compares what Tanny
  extracts with what Temporal Typing's front-end extracts. Only verdicts
  show a difference.

## Translation: `crates/tanny-translate`

| file | what a PASS trusts it for | checked by |
| --- | --- | --- |
| `expr.rs` | each Python expression as TLA⁺, with Python's meaning, or a refusal | the oracle (`diff`, `matrix`, `replay`); guards; conformance; unit tests |
| `body.rs` | each action body as a TLA⁺ expression over a record: `return`, `raise`, `assert`, `break`, `continue`, loops | the oracle; guards; conformance. `Lowering.tla` models its rules against a machine that runs one statement at a time |
| `lib.rs` | the modules and `Main.cfg`: `Init`, `Next`, the clauses, constraints, symmetry, fairness, properties, refinements, function contracts, calls by contract | conformance; the oracle, for what the reference checks; `ByContract.tla` models a call by its contract |
| `Py.tla` | Python's meaning of each operator that TLA⁺ does not share | `MCPy.tla`: its operators against the values that CPython gives, with Manyan and with TLC, and planted bugs. The oracle checks the rest, end to end: where Python raises (`PyFail` and its callers, such as `PyLocal`, `PyUnpack` and `PyLoop`) |

- **The TLA⁺ models check models, not the Rust.** `Lowering.tla` and
  `ByContract.tla` state the rules that `body.rs` and `lib.rs` follow. If
  the Rust does not follow them, only the oracle and conformance can find
  it.
- **Not checked independently:** the reference does not check properties,
  fairness, refinement or symmetry, an action without a body, an `Init`
  that it cannot enumerate, or more than 20000 states
  (`tests/reference.py`, `Skip`). The translation of these is checked only
  against the verdicts that conformance states and Tanny's tests. TLC
  does not check the translation, because it reads the same TLA⁺.

## Model checking: Manyan

Manyan (crates.io `manyan`, 0.26.0, a C11 engine linked in) gives the
states reached, the first failure, its trace, and a status. A PASS trusts
it to read the TLA⁺ as TLA⁺ means it, to reach every state, and to report
each violation.

- **Checked by:** TLC each night (`make tlc-diff`). It must find the same
  verdict, the same number of distinct states for a PASS, and for a FAIL,
  the same kind of failure at a trace of the same length. `make tla-oracle`
  compares the states of the TLA⁺ models. `make bench` has TLC count the
  states of each PASS in `bench/`. The oracle compares states, failures and
  trace lengths with CPython, end to end.
- **Not checked:** `--workers` above 1, but for one test of Tanny's (4
  states, 2 workers): conformance, the oracle, fuzz and TLC run one worker.
  For properties and fairness, only TLC and the verdicts that conformance
  states check Manyan, because the reference does not check them. TLC is
  not given a `Cover`, or the contract that a call by contract checks
  first. The verdict of `tanny check --trace` is Manyan's trace
  validation, which nothing else checks. `--simulate` never gives a PASS.

## Verdicts: `crates/tanny`

| file | what a PASS trusts it for | checked by |
| --- | --- | --- |
| `check.rs` | the job given to Manyan; the PASS, FAIL or ERROR read from its outcome, by the tags of `Assert` and the obligations; each contract by its own check first; `Cover`, never-taken actions, never-run lines and never-triggered `leads_to`, from a second run with marks | conformance (verdict, kind, name, warnings); the oracle (kind, name, trace length, and with `--trace`, that a FAIL's trace is a behavior of the model); TLC each night; Tanny's tests |
| `ir.rs`, and `crates/tanny-ir` (`lower.rs`, `Ir.tla`, `ir.rs`) | a TypeScript file or an IR document, checked as a Python model is | Tanny's tests (`tests/ir.rs`); nothing else: see [TypeScript](#typescript) |
| `main.rs`, `crates/tanny-cli` | the command line and the exit code | Tanny's tests |

`clauses.rs` and `diff.rs` (`tanny diff`), `itf.rs`, `mutate.rs`,
`mutate_ir.rs`, `mcp.rs` and `skill.rs` do not decide a verdict.
`validate.rs` decides the verdict of `tanny check --trace`. Tanny's tests
check them.

- **Not checked:** no check that fails runs random TypeScript
  specifications. `make coverage` runs Temporal Typing's
  `typescript/fuzz/diff.py` and ignores its result. `Ir.tla` has no model
  like `MCPy.tla`, and `make tlc-diff` reads only Python files.

## Temporal Typing's suite

`tests/temporal-typing` is a submodule, pinned at a release. The oracle
reads models with its front-end, and conformance takes its `Expected:`
verdicts as Python's meaning. `KNOWN` in `scripts/conformance.py` lists
each verdict that Tanny gives differently, with why. Tanny does not check
the suite's verdicts. The suite is the specification that Tanny conforms
to.

## The reference

`tests/reference.py` is the oracle. It shares Temporal Typing's front-end
with the suite. It has been wrong before (list defaults, a progress line
read as a count), and only a disagreement with Tanny finds such a bug.

## Trusted by design

A check does not examine these. A PASS names the first two in its
detail, and `tanny diff` reports when they narrow:

- the domains, `state_constraint` and `Symmetry` that bound the check;
- the contract of an `Opaque` function, or of a function in a module whose
  body Tanny cannot read (`trusted:`);
- that integers stay within what TLA⁺ holds: Tanny refuses a model that
  goes past this, when Manyan's message says so.

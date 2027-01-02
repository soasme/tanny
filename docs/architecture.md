# Architecture

Tanny is structured as a pipeline that takes Python or TypeScript source files, extracts Temporal Typing declarations without running the code, translates each model into TLA⁺ with the semantics of its language, runs Manyan in process, and maps Manyan's results back into verdicts and traces in the file's language.

Python goes through four stages:

```text
Python source (.py)
       │
       ▼
 tanny-frontend    Parse with ruff_python_parser, resolve imports & names, extract IR & diagnostics
       │
       ▼
 tanny-translate   Lower specs, bodies, refinements, and contracts to TLA⁺ + Main.cfg + Py.tla
       │
       ▼
     manyan        Run Manyan C11 engine in process via manyan-sys FFI; capture output & values
       │
       ▼
     tanny         Decode obligations, tagged Asserts, and traces into PASS / FAIL / ERROR verdicts
```

TypeScript takes the same last two stages. Before them, Temporal Typing's TypeScript front-end writes a Temporal IR document, and `tanny-ir` translates it:

```text
TypeScript source (.ts)
       │
       ▼
 temporal-typing   Temporal Typing's TypeScript front-end, run with node: type-check, write a Temporal IR document
       │
       ▼
 Temporal IR       JSON document of specs, models, action bodies & diagnostics (a .json file is checked from here)
       │
       ▼
   tanny-ir        Lower specs, bodies, refinements, and contracts to TLA⁺ + Main.cfg + Ir.tla
       │
       ▼
     manyan, tanny, as for Python
```

Blood (experimental) takes the same road. The `blood` module asks the Blood compiler for the signatures and types of a package and the IR it lowers each function to, and writes the same Temporal IR document, whose `language` is `blood`. Each function becomes a machine of the compiler's blocks, one `pc` and the locals of its instructions, with the calls inlined. [Checking Blood code](blood.md) says what it reads and refuses.

```text
Blood package
       │
       ▼
 blood (compiler)  `blood map`, `blood show`, `blood build --emit ir`: signatures, types, the IR of each function
       │
       ▼
 blood (module)    Write a Temporal IR document: the state, the actions, a block machine for each body
       │
       ▼
 tanny-ir, manyan, tanny, as for TypeScript
```

## Workspace Layout

The Cargo workspace contains five crates, with [`manyan`](https://crates.io/crates/manyan) (from [`soasme/manyan`](https://github.com/soasme/manyan)) pulled from crates.io to embed the Manyan C11 engine in process:

| Crate | Path | Role |
| --- | --- | --- |
| `tanny` | [`crates/tanny`](../crates/tanny) | Binary crate. Drives both pipelines, runs the TypeScript front-end (`ir.rs`), formats text and JSON verdicts, decodes counterexamples into Python or TypeScript syntax, and maps outcomes to exit codes. |
| `tanny-cli` | [`crates/tanny-cli`](../crates/tanny-cli) | `clap` CLI definition of every command. |
| `tanny-frontend` | [`crates/tanny-frontend`](../crates/tanny-frontend) | Static Python front-end implementing [checker.md](https://github.com/soasme/temporal-typing/blob/main/docs/checker.md) §1–3 and §6. |
| `tanny-translate` | [`crates/tanny-translate`](../crates/tanny-translate) | Translator from the Python front-end's IR to TLA⁺ modules and model configurations (checker.md §4–5). |
| `tanny-ir` | [`crates/tanny-ir`](../crates/tanny-ir) | Reads a [Temporal IR](https://github.com/soasme/temporal-typing/blob/main/docs/ir.md) document and translates its models to TLA⁺ with [`Ir.tla`](../crates/tanny-ir/src/Ir.tla). This is the path of TypeScript. |

Python packaging is handled by `maturin` (`bindings = "bin"` in `pyproject.toml`), with a thin wrapper in [`python/tanny`](../python/tanny) that locates the installed binary for `python -m tanny`.

## Python Front-End (`tanny-frontend`)

`tanny_frontend::load(paths, roots)` returns a `Program` without executing any Python code:

1. **File collection & parsing:** Collects `.py` files from `paths` (recursively for directories, skipping dotfiles and `__pycache__`) and parses each file with `ruff_python_parser`.
2. **Transitive imports:** Scans `from ... import ...` statements and opens referenced local modules found under `--root` directories or the importing file's package root. Only files explicitly passed by the user have their `Model(...)` bindings checked.
3. **Extraction into IR:** Extracts `@spec` classes (`Spec`), module-level contract and helper functions (`Function`), `ModelValue` subclasses (`sorts`), and `Model(...)` bindings (`Model`). Python expressions and method bodies are preserved as `ruff_python_ast` nodes so translation can operate directly on the AST with accurate source locations.
4. **Unit-scoped diagnostics:** Diagnostics are tagged with the unit (specification, contract, or model) they invalidate, or `None` for file-wide errors such as syntax errors. `Program::diagnostics_of(model)` collects only the diagnostics belonging to that model, the unit it checks, and any specifications it transitively refines—so an error in one unrelated model does not block other models in the same run.

## Python Translation (`tanny-translate`)

`tanny_translate::translate(program, model)` produces a `Translation` containing:

- `modules`: `Main.tla` plus one module (`Abs<N>_<Name>.tla`) for each refined abstract specification.
- `cfg`: `Main.cfg` with `SPECIFICATION Spec`, `CONSTANTS`, `INVARIANT`, `PROPERTY`, `CONSTRAINT`, `ACTION_CONSTRAINT`, and `SYMMETRY`.
- Metadata maps (`obligations`, `variables`, `model_values`, `actions`, `domains`) used by Tanny to interpret Manyan's result and render Python traces.

### Value Mapping and `Py.tla`

Every translated module extends `Integers`, `Sequences`, `FiniteSets`, `TLC`, and `Py` ([`crates/tanny-translate/src/Py.tla`](../crates/tanny-translate/src/Py.tla)).

| Python type / value | TLA⁺ representation |
| --- | --- |
| `bool` (`True`, `False`) | `TRUE`, `FALSE` |
| `int` | TLA⁺ integer |
| `str` | TLA⁺ string |
| `None` | Model value `None` |
| `ModelValue` subclass instance `S('a')` | Model value `S_a` |
| `tuple[T, ...]`, `list[T]` | TLA⁺ sequence `<<...>>` |
| `frozenset[T]`, `set[T]` | TLA⁺ set `{...}` |
| `dict[K, V]` | TLA⁺ function (`PyEmpty` for `{}`) |

Because TLA⁺ and Python disagree on several operations, `Py.tla` supplies Python-compatible helpers:

- **Arithmetic:** `PyDiv` (floor division, raising on zero) and `PyMod` (divisor-sign remainder).
- **Sequences:** 0-based and negative indexing (`PyIx`, `PySetIx`), clamping slices (`PySlice`), `PyRange` / `PyRange3`, `PyIn`, `PyCount`, `PyIndex`, `PyTimes`, `PyPop`, `PyLast`, `PyReversed`, `PySum`, `PySortSeq`.
- **Sets & dicts:** `PySumSet`, `PyMinSet`, `PyMaxSet`, `PySorted`, `PyKey`, `PyGet`, `PyPut`, `PyDel`, `PyValues`, `PyItems`, `PyDiscard`, `PyRemove`.
- **Runtime errors:** `PyFail(msg)` invokes `Assert(FALSE, "tanny|runtime|" \o msg)` so Python runtime errors (division by zero, out-of-range index, `KeyError`, empty `pop`) surface as `FAIL runtime` rather than opaque TLA⁺ evaluation errors.

### Method Body Lowering

Imperative Python method bodies (`crates/tanny-translate/src/body.rs`) are lowered to pure TLA⁺ expressions over a state record:

```tla
[s_x |-> x, ..., l_tmp |-> Undef, o |-> "go", ret |-> None, line |-> 0]
```

- `s_<var>` holds each specification variable; `l_<name>` holds each local variable assigned in the body (initialized to model value `Undef`).
- `o` tracks control flow: `"go"` (normal execution), `"ret"` (with return value in `ret`), `"raise"`, `"assert"` (with source line in `line`), `"brk"`, or `"cnt"`.
- Statements chain via `LET st1 == ... st2 == ... IN ...`, short-circuiting whenever `o # "go"`.
- `while` and `for` loops are lowered to `RECURSIVE` helper operators that handle `break` (`"brk"`), `continue` (`"cnt"`), `return`, `raise`, and `assert`.
- A `raise` sets `o = "raise"`, and the enclosing action requires `r.o # "raise"`, modeling raised exceptions as disabled transitions (consistent with Temporal Typing's semantics).

Supported body statements include assignments (`=`, annotated assignment, augmented assignment, tuple unpacking, list/dict subscript assignment), `del d[k]`, in-place collection mutators (`list.append`/`extend`/`pop`/`clear`, `set.add`/`discard`/`remove`/`clear`/`update`, `dict.update`/`clear`/`pop`), `if`/`elif`/`else`, `while`, `for`, `break`, `continue`, `return`, `raise`, `assert`, and `pass`. Unsupported constructs (`try`, `with`, `match`, `global`/`nonlocal`, nested `def`/`class`, local `import`, `for`/`while ... else`, chained assignment) are rejected cleanly with `ERROR unsupported`.

### Operational Obligations via Tagged `Assert`

Invariants, `Where` type refinements on variables, `ActionInvariant`, `Assume`, and `Property` clauses map directly to TLA⁺ `INVARIANT`, `ASSUME`, and `PROPERTY` declarations and are recorded in `Translation::obligations`.

Operational obligations inside an action step are encoded as `Assert(..., "tanny|<kind>|<action>|<detail>")`:

- `tanny|assertion|<action>|<line>` — a Python `assert` failed.
- `tanny|conformance|<action>|frame <var>` — a body modified a variable outside its `Modifies` frame.
- `tanny|conformance|<action>|predicate` — a body's resulting state disagreed with its `Action` predicate.
- `tanny|conformance|<action>|ensures|<i>` — the action's `Ensures` at index `i` failed.
- `tanny|conformance|<action>|result|<i>` — the return value violated the return type's `Where` at index `i`.
- `tanny|runtime|<msg>` — a Python runtime failure from `PyFail`.

When Manyan reports an assertion failure, Tanny parses the `"tanny|..."` tag from the output to produce the exact `FAIL` kind, action name, and detail; the index names the clause whose line the verdict gives.

### Refinements

For each `-> Refines[AbstractSpec]` mapping on a concrete specification:

1. `tanny-translate` emits a separate module `Abs<N>_<AbstractSpec>.tla` for the abstract specification.
2. `Main.tla` instantiates it via `R<N> == INSTANCE Abs<N>_<AbstractSpec> WITH <mapping>`.
3. Each proof obligation is exported as an individual TLA⁺ `PROPERTY`—`R<N>_init`, `R<N>_step` (`[][R<N>!Next]_(R<N>!vars)`), and one property per abstract fairness clause, invariant, action invariant, and temporal property—so a failure identifies which refinement obligation broke.

### Function Contracts

A `Model` targeting a standalone function with `Requires` / `Ensures` translates to a single-step specification whose `Init` quantifies `arg_<p>` over each parameter's domain and sets `result = IF Guard THEN F_fn(...) ELSE None`, with `Next == UNCHANGED vars`, `check_deadlock = false`, and an invariant `Contract == Guard => <ensures and return Where>`.

## TypeScript Front-End and Temporal IR (`tanny-ir`)

Tanny has no TypeScript parser. TypeScript's meaning depends on its compiler's types, so a `.ts` file goes through [Temporal Typing's TypeScript front-end](https://github.com/soasme/temporal-typing/tree/main/typescript) first:

1. **Find the front-end:** `crates/tanny/src/ir.rs` runs the command `TANNY_TYPESCRIPT` names, else the `node_modules/.bin/temporal-typing` in the nearest directory above the file, else `temporal-typing` on `PATH`. With none, the verdict is `ERROR no-front-end`.
2. **Read the file:** `temporal-typing --ir FILE` type-checks it with TypeScript's compiler and prints a Temporal IR document, the JSON that [docs/ir.md](https://github.com/soasme/temporal-typing/blob/main/docs/ir.md) defines. The document holds its specifications, models, clauses, action bodies and diagnostics, with the line of each. The front-end exits 1 when the document has errors, and the document says which. A `.json` document is read the same way, without a front-end.
3. **Collect files:** A directory gives each `.ts`, `.mts`, `.cts` and `.tsx` file under it that imports from `temporal-typing`, after its Python files. Declaration files (`.d.ts`), hidden directories and `node_modules` are skipped.
4. **Errors:** A diagnostic of the document names the model it invalidates, as in Python, so an error in one model does not block another. Errors outside every model are `unread`.

`tanny_ir::translate(document, model)` gives the same `Translation` as `tanny-translate`: a `Main.tla`, a module for each refined specification, and a `Main.cfg`. Its TLA⁺ extends `Ir` ([`Ir.tla`](../crates/tanny-ir/src/Ir.tla)) in place of `Py`. `Ir.tla` holds the operators of the IR whose TLA⁺ meaning differs: checked integer ranges (`IrIn`, `IrWrap`), floor and truncating division, 0-based indexing (`IrAt`, `IrSet`), slices, `IrFirst`, `IrLast`, `IrDropLast` and the others of a sequence. A runtime failure is `IrFail(msg)`, which asserts `"tanny|runtime|" \o msg`, so it reads as `FAIL runtime` as in Python.

Method bodies lower as in Python (a record of state and locals, `o` for control flow, loops as recursive operators), and the obligations are the same tagged `Assert`s: `tanny|assertion|...`, `tanny|conformance|<action>|predicate`, `frame <var>`, `ensures|<i>`. So the checking step below does not know the language. It decodes a trace into the source language from the document's `language`: a TypeScript set prints as `Set {1, 2}`, a map as `Map {k => v}`, a tuple as `[a, b]`, and `None` as `undefined`.

What the document gives that Python's front-end gives from syntax, TypeScript gets from the front-end, with one difference: a model of a document gives its domains by parameter, not by type, so `--inductive` refuses it. `check --plain` reads a `.ts` module as code, not as a specification: `crates/tanny/src/plain_typescript.mjs`, which node runs with the TypeScript compiler of the front-end, writes the module as the same kind of document, without running the front-end. `tanny lsp` publishes the diagnostics of Python files only.

A translation of a document that Manyan rejects is Tanny's bug, or the front-end's, as in Python.

## Checking and Error Invariant (`tanny` + `manyan`)

Tanny writes `Py.tla` (`Ir.tla` for a TypeScript file), the translated modules, and `Main.cfg` into a temporary directory and calls `manyan::check`.

A core design invariant of Tanny is:

> **A translation that Manyan rejects with a parse, config, or untagged evaluation error is always Tanny's bug, reported as `ERROR internal`—never as a user `FAIL`.**

Every user error is caught in `tanny-frontend`, `tanny-translate`, the TypeScript front-end or `tanny-ir` with a source location, or turned into a tagged `Assert` / named obligation.

## Conformance Testing

Tanny is validated against Temporal Typing's conformance suite, pinned as a Git submodule at [`tests/temporal-typing`](../tests/temporal-typing).

- [`scripts/conformance.py`](../scripts/conformance.py) parses the `Expected:` block from each `.py` file's module docstring in `tests/temporal-typing/tests/checker` and `tests/temporal-typing/examples`, runs `tanny check --json`, and asserts that every model's verdict, failure/error kind, failing name, and warnings match.
- Any intentional divergence from the pinned upstream suite must be documented with rationale in `KNOWN` inside `scripts/conformance.py`.
- `make check` runs `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `make conformance`.
- TypeScript is checked by the tests of `tanny` (`crates/tanny/tests/ir.rs` and the documents in `tests/ir/`), and by `make coverage`, which runs the TypeScript examples of the suite. [Testing](testing.md) lists what no check of TypeScript covers.

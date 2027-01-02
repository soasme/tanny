# Tanny

<p align="center"><img src="docs/logo.svg" alt="Tanny logo: a butterfly" width="240"></p>

[![CI](https://github.com/soasme/tanny/actions/workflows/ci.yml/badge.svg)](https://github.com/soasme/tanny/actions/workflows/ci.yml)
[![PyPI](https://img.shields.io/pypi/v/tanny)](https://pypi.org/project/tanny/)
[![Python](https://img.shields.io/pypi/pyversions/tanny)](https://pypi.org/project/tanny/)
[![License: MIT](https://img.shields.io/github/license/soasme/tanny)](https://github.com/soasme/tanny/blob/main/LICENSE)

**Tanny** is a static model checker for Python code and for Python and TypeScript specifications written with [Temporal Typing](https://github.com/soasme/temporal-typing), which is optional.

Website: [tanny.julin.ai](https://tanny.julin.ai), with the manual, a quick start, and the internals.

Temporal Typing expresses state-machine specifications (invariants, actions, preconditions, postconditions, fairness, temporal properties, and refinements) as ordinary Python type annotations, or in TypeScript as decorators and types. Tanny reads a Python file's declarations from source with Ruff's parser, without executing user code. It reads a TypeScript file through Temporal Typing's TypeScript front-end, which type-checks the file and writes it as a Temporal IR document. Tanny translates each `Model` into TLA⁺ with the semantics of its language and model-checks it in process using [Manyan](https://github.com/soasme/manyan).

The verdicts are the same for both languages. A few commands and flags take only Python: [the table below](#python-and-typescript) lists each.

Tanny is written in Rust and distributed as a self-contained CLI and Python package with no JVM dependency.

## Features

- **Python and TypeScript:** Checks `.py` and `.ts` files, and Temporal IR documents (`.json`) that any front-end wrote, with the same verdicts and exit codes.
- **Blood (experimental):** Checks a [Blood](https://blood-lang.org) package as it checks Python code, reading what Blood's own compiler says of it: [Checking Blood code](docs/blood.md). It is not part of a release yet.
- **Static source analysis:** Parses Python files with Ruff's parser without importing or executing user modules. For TypeScript, runs Temporal Typing's front-end, which type-checks the file and does not run it.
- **Full specification coverage:** Implements the [Temporal Typing checker specification](https://github.com/soasme/temporal-typing/blob/main/docs/checker.md), checking assumptions, invariants, action invariants, temporal properties under weak and strong fairness, method-body conformance, frame conditions, assertions, function contracts, deadlocks, and refinements.
- **Source-level counterexamples:** Reports failing traces in terms of the file's own actions, arguments, and state variables, in Python or TypeScript syntax.
- **In-process TLA⁺ model checking:** Embeds [Manyan](https://github.com/soasme/manyan) natively with deterministic multi-worker state exploration (`--workers`).
- **CI-friendly output:** Supports human-readable output, `--quiet` filtering, versioned `--json` reports ([check.v1.json](docs/schemas/check.v1.json), [translate.v1.json](docs/schemas/translate.v1.json), [mutate.v1.json](docs/schemas/mutate.v1.json)), and standard exit codes.
- **Inspectable translation:** Emits the generated TLA⁺ modules and model configuration via `tanny translate`.
- **Mutation testing of specifications:** `tanny mutate` plants small bugs in action bodies and names each one the specification still passes.
- **MCP server:** Exposes `check`, `translate` and `mutate` to AI coding agents over stdio via `tanny mcp`. `mutate` takes Python only.

## Installation

Prebuilt wheels are published to PyPI for Linux (`x86_64`, `aarch64`) macOS (`arm64`, `x86_64`), and Windows (`x86_64`), requiring Python 3.10 or later. Checking TypeScript also needs Node.js 22 or later and the `temporal-typing` npm package: see [TypeScript](#typescript). On Windows a check runs with one worker: `--workers` is accepted and has no effect.

Install globally with [uv](https://docs.astral.sh/uv/):

```sh
uv tool install tanny
```

Or run without installing:

```sh
uvx tanny check examples/
```

Or install into a Python environment with `pip`:

```sh
pip install tanny
```

Or with [Homebrew](https://brew.sh), built from source:

```sh
brew tap soasme/tanny https://github.com/soasme/tanny
brew trust soasme/tanny  # Homebrew 7 and later load formulae only from trusted taps
brew install tanny
```

Or with Cargo, built from source, which needs Rust 1.98 or later and a C11 compiler (for the `manyan` crate):

```sh
cargo install tanny
```

When installed in a Python environment, `tanny` can also be invoked as a module:

```sh
python -m tanny check examples/
```

### Building from source

Building from source requires a Rust toolchain (1.98 or later) and a C11 compiler (for building the `manyan` crate):

```sh
git clone https://github.com/soasme/tanny.git
cd tanny
cargo build --release
```

The compiled binary is written to `target/release/tanny`.

## Quick Start

Save a pool of two slots, ordinary Python with nothing of Tanny's in it, and check it:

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

Tanny reads the file without running it. Its values that can change are the state, its public functions the actions, and a reachable `assert` that fails is a `FAIL`, with the calls that lead to it. The word in each line, `(extracted)`, says the file was read as code: [Checking your own code](docs/plain.md) gives the whole contract. TypeScript does not support it yet: a `.ts` file is checked as a TypeScript specification.

To say more than the code does, write a specification with [Temporal Typing](https://github.com/soasme/temporal-typing), optional: a file that declares a model with it is read as written, and its annotations in a file of code add invariants, domains and checked writes ([Annotations](docs/plain.md#annotations)). Save the hour clock, a clock that shows only the hour, and check it:

```python file=specs/hour_clock.py
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Invariant, Model, State, prime, spec


@spec(
    init=Init(lambda s: s.hr in range(1, 13)),
    type_ok=Invariant(lambda s: s.hr in range(1, 13)),
)
@dataclass
class HourClock:
    hr: State[int]

    def tick(self) -> Annotated[None, Action(lambda s: prime(s.hr) == (s.hr + 1 if s.hr != 12 else 1))]:
        self.hr = self.hr + 1 if self.hr != 12 else 1


hour_clock_model = Model(HourClock)
```

```sh
tanny check specs/hour_clock.py
```

```text
PASS specs/hour_clock.py::hour_clock_model  12 states
```

```ts file=specs/hour_clock.ts
import { action, init, invariant, Model, prime, range, spec, type State } from "temporal-typing";

@spec({
  init: init((s: HourClock) => range(1, 13).includes(s.hr)),
  typeOk: invariant((s: HourClock) => 1 <= s.hr && s.hr <= 12),
})
export class HourClock {
  hr!: State<number>;

  @action((s: HourClock) => prime(s.hr) === (s.hr !== 12 ? s.hr + 1 : 1))
  tick(): void {
    this.hr = this.hr !== 12 ? this.hr + 1 : 1;
  }
}

export const hourClockModel = new Model(HourClock);
```

```sh
tanny check specs/hour_clock.ts
```

```text
PASS specs/hour_clock.ts::hourClockModel  12 states
```

These are Temporal Typing's `examples/hour_clock.py` and `typescript/examples/hour_clock.ts`. `tanny check` takes files and directories and reads each file as it is: each `Model(...)` found in them receives one verdict (`PASS`, `FAIL`, or `ERROR`), and so does each module of code with something to check. A directory skips the files with nothing to check, and says how many. A TypeScript file needs the front-end: see [TypeScript](#typescript).

### TypeScript

Tanny checks a `.ts` file as the [Temporal IR](https://github.com/soasme/temporal-typing/blob/main/docs/ir.md) document that Temporal Typing's TypeScript front-end writes of it. The front-end type-checks the file with TypeScript's compiler, so it needs Node.js 22 or later. Install it in the project (`npm install temporal-typing`), and Tanny runs the `node_modules/.bin/temporal-typing` above the file, else the `temporal-typing` on `PATH`; `TANNY_TYPESCRIPT` names another command. That command is the project's own code, as its `npm` dependencies are: check a TypeScript file only in a checkout you would run `npm install` in.

Check the hour clock of the [Quick Start](#quick-start) as `specs/hour_clock.ts`. A directory is checked with each TypeScript file under it that imports from `temporal-typing`, as with each Python file. A Temporal IR document (`.json`) that any front-end wrote is checked the same way. A `FAIL` prints its trace in TypeScript syntax, with the TypeScript file's lines.

### Python and TypeScript

`tanny check`, `tanny translate`, `tanny mutate` and `tanny mcp` read both languages, with these differences:

| | Python | TypeScript |
| --- | --- | --- |
| `check`: verdicts, `--json`, `--quiet`, `--model`, `--workers`, `--simulate`, `--itf`, `--strict`, `--trace`, `--timeout`, `--memory` | yes | yes |
| `check --inductive` | yes | no: `ERROR unsupported`, as its models give domains by parameter, not by type |
| `check` of code without Temporal Typing | yes: a Python file is read as it is | yes, with `--plain`: [what it reads](docs/plain.md#typescript) |
| `translate`, `translate --json` | yes | yes |
| `mutate` of a file | yes | yes |
| `mutate` of a directory, and the MCP `mutate` tool | yes | no |
| `diff` of two `check --json` reports | yes | yes |
| `--root`, and `[tool.tanny]` `root` | yes | no: TypeScript's compiler finds imports |
| diagnostics of the front-end in `tanny check --json` | yes | yes |
| diagnostics in an editor, `tanny lsp` | yes | no |
| WebAssembly build in `javascript/` | yes | no |

## Usage

`tanny` provides seven subcommands: `check`, `translate`, `mcp`, `diff`, `skill`, `mutate` and `lsp`. Each works on Python; [TypeScript](#python-and-typescript) is read by `check`, `translate`, `mutate`, `mcp` and `diff`.

### `tanny check`

Check every `Model` in the given Python and TypeScript files and directories:

```sh
tanny check [OPTIONS] <PATHS>...
```

| Option | Description |
| --- | --- |
| `--root <DIR>` | Search `<DIR>` for Python imports before each file's own directory. May be repeated. |
| `-m, --model <NAME>` | Check only models matching `<NAME>`. May be repeated. |
| `--json` | Emit verdicts and diagnostics as JSON. |
| `-q, --quiet` | Suppress `PASS` verdicts in text output. |
| `--workers <N>` | Number of worker processes expanding states per check (default: `1`). |

Examples:

```sh
# Search src/ for imports when checking specs under tests/specs/
tanny check --root src/ tests/specs/

# Check a single model with 4 workers
tanny check -m impl_model --workers 4 examples/die_hard.py

# Emit machine-readable JSON output for CI
tanny check --json examples/
```

A `[tool.tanny]` table in `pyproject.toml` gives the defaults of `paths`, `--root` and `--workers`, so `tanny check` alone runs the project's check; flags given override it. See the [manual](docs/manual.md#configuration).

### `tanny translate`

Print the TLA⁺ modules and `Main.cfg` configuration generated for a specific model of a Python or TypeScript file:

```sh
tanny translate [--root <DIR>] <PATH> <MODEL>
```

Example, the first lines of the hour clock's TLA⁺:

```python file=specs/hour_clock.py
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Invariant, Model, State, prime, spec


@spec(
    init=Init(lambda s: s.hr in range(1, 13)),
    type_ok=Invariant(lambda s: s.hr in range(1, 13)),
)
@dataclass
class HourClock:
    hr: State[int]

    def tick(self) -> Annotated[None, Action(lambda s: prime(s.hr) == (s.hr + 1 if s.hr != 12 else 1))]:
        self.hr = self.hr + 1 if self.hr != 12 else 1


hour_clock_model = Model(HourClock)
```

```sh
tanny translate specs/hour_clock.py hour_clock_model | head -8
```

```text
\* Main.tla
---- MODULE Main ----
EXTENDS Integers, Sequences, FiniteSets, TLC, Py
VARIABLES v_hr
vars == <<v_hr>>
Cur == [s_hr |-> v_hr]
Run_tick == LET st0 == [s_hr |-> v_hr, o |-> "go", ret |-> None, line |-> 0] IN LET st1 == [st0 EXCEPT !.s_hr = (IF (st0.s_hr # 12) THEN (st0.s_hr + 1) ELSE 1)] IN st1
A_tick ==
```

```ts file=specs/hour_clock.ts
import { action, init, invariant, Model, prime, range, spec, type State } from "temporal-typing";

@spec({
  init: init((s: HourClock) => range(1, 13).includes(s.hr)),
  typeOk: invariant((s: HourClock) => 1 <= s.hr && s.hr <= 12),
})
export class HourClock {
  hr!: State<number>;

  @action((s: HourClock) => prime(s.hr) === (s.hr !== 12 ? s.hr + 1 : 1))
  tick(): void {
    this.hr = this.hr !== 12 ? this.hr + 1 : 1;
  }
}

export const hourClockModel = new Model(HourClock);
```

```sh
tanny translate specs/hour_clock.ts hourClockModel | head -8
```

```text
\* Main.tla
---- MODULE Main ----
EXTENDS Integers, Sequences, FiniteSets, TLC, Ir
VARIABLES v_hr
vars == <<v_hr>>
Cur == [s_hr |-> v_hr]
Run_tick == LET st0 == [s_hr |-> v_hr, o |-> "go", ret |-> None, line |-> 0] IN LET S2(p1) == [p1 EXCEPT !.s_hr = (IF (p1.s_hr # 12) THEN (p1.s_hr + 1) ELSE 1)]
      st3 == S2(st0) IN st3
```

With `--json`, it gives every model's modules and configuration (or just
`<MODEL>`'s), or the error that refused it, with `Py.tla` once as `prelude`
and the errors outside every model as `unread`; it exits 2 if any is refused:

```sh
tanny translate --json examples/die_hard.py
```

For TypeScript, the model is the exported name, and the modules extend `Ir` in place of `Py`.

### `tanny mcp`

Run Tanny as a [Model Context Protocol (MCP)](https://modelcontextprotocol.io/) server over stdio, exposing `check`, `translate` and `mutate` to coding agents. `check` and `translate` take Python and TypeScript files; `mutate` takes Python only:

```json
{
  "mcpServers": {
    "tanny": {
      "command": "uvx",
      "args": ["tanny", "mcp"]
    }
  }
}
```

### `tanny lsp`

[experimental] Run Tanny as a Language Server over stdio: your editor shows the front-end's diagnostics of each Python file as you edit it, without checking a model. It reads Python only: a TypeScript file gets no diagnostics. The [manual](docs/manual.md#tanny-lsp) has Neovim and Helix settings.

### `tanny diff`

Name each model a later `tanny check --json` report checks less than an earlier one: a model no longer checked or no longer passing, a domain that lost values, a new `state_constraint` or `Symmetry`, a new warning, more lines of action bodies that no reachable state runs, deadlock no longer checked, an action no longer taken, and a clause dropped (`drops invariant small`), edited (`changes ensures of bump`) or added where it narrows the check (`adds requires to withdraw`). It exits 1 when it names any:

```sh
tanny diff base.json head.json
```

### `tanny mutate`

A PASS says the code satisfies the specification, not that the specification constrains the code. Plant small bugs in the action bodies of each model that passes (an integer one off, `+` for `-`, `<` for `<=`, `and` for `or`, a condition negated, a statement deleted, a different return value) and name each one the specification still passes. It exits 1 when one survives. Here the invariant holds of any counter, so no bug in `tick` is found:

```python file=specs/counter.py
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Invariant, Model, State, spec


@spec(
    init=Init(lambda s: s.n == 0),
    not_negative=Invariant(lambda s: s.n >= 0),
)
@dataclass
class Counter:
    n: State[int]

    def tick(self) -> Annotated[None, Action()]:
        self.n = (self.n + 1) % 4


counter_model = Model(Counter)
```

```sh
tanny mutate specs/counter.py
```

```text
specs/counter.py::counter_model  killed 0 of 6
specs/counter.py:16  tick  self.n = (self.n + 1) % 4 → pass  survives
specs/counter.py:16  tick  self.n + 1 → self.n - 1  survives
specs/counter.py:16  tick  1 → 0  survives
specs/counter.py:16  tick  1 → 2  survives
specs/counter.py:16  tick  4 → 3  survives
specs/counter.py:16  tick  4 → 5  survives
```

```ts file=specs/counter.ts
import { action, init, invariant, Model, spec, type State } from "temporal-typing";

@spec({
  init: init((s: Counter) => s.n === 0),
  notNegative: invariant((s: Counter) => s.n >= 0),
})
export class Counter {
  n!: State<number>;

  @action()
  tick(): void {
    this.n = (this.n + 1) % 4;
  }
}

export const counterModel = new Model(Counter);
```

```sh
tanny mutate specs/counter.ts
```

```text
specs/counter.ts::counterModel  killed 1 of 6
specs/counter.ts:11  tick  this.n = int.rem_trunc(this.n + 1, 4) → (deleted)  survives
specs/counter.ts:11  tick  1 → 2  survives
specs/counter.ts:11  tick  1 → 0  survives
specs/counter.ts:11  tick  4 → 5  survives
specs/counter.ts:11  tick  4 → 3  survives
```

A TypeScript file is mutated the same way, and shown in TypeScript (a directory of TypeScript files is not read).

### `tanny skill`

Print the agent skill of the Temporal Typing release this Tanny checks, so an agent reads the one that matches the tools it runs; `tanny skill references/patterns.md` prints a file it links to:

```sh
tanny skill
```

## Verdicts and Exit Codes

`tanny check` assigns one verdict per model as defined in the [checker specification](https://github.com/soasme/temporal-typing/blob/main/docs/checker.md):

| Verdict | Meaning |
| --- | --- |
| `PASS` | Every obligation holds for all reachable states within the model's bounds. Prints the distinct state count, parameter domains, state constraint, and symmetry sets. |
| `FAIL` | A specification obligation was violated. Prints the failure kind, failing clause or action name, detail, and a counterexample trace in the file's language. |
| `ERROR` | The model could not be checked (invalid declaration, unsupported construct, vacuous initial state, no TypeScript front-end, or internal error). Prints a `file:line` diagnostic. |

**Failure kinds:** `invariant`, `action-invariant`, `property`, `assumption`, `refinement`, `contract`, `deadlock`, `conformance` (method body violating its `Action`, `Ensures`, frame, or return-type `Where`), `assertion` (failing `assert`), and `runtime` (evaluation error such as out-of-range indexing).

### Exit codes

`tanny check` exits:

| Code | Meaning |
| --- | --- |
| `0` | Every model passes, is `INCONCLUSIVE` with `--simulate`, or none is selected. |
| `1` | A model fails, and none is an `ERROR`. |
| `2` | A model is an `ERROR`, a file cannot be read, or the arguments are wrong. |

Every command exits `0` when it finds nothing, `1` when it finds something, and `2` when it cannot do what it was asked: the [manual](docs/manual.md#exit-codes) gives each command's, and which commands and flags are [experimental](docs/manual.md#stability).

### JSON output

Passing `--json` writes a JSON object containing `verdicts`, top-level `diagnostics`, and `unread`, the errors outside every model (a file that does not compile):

```json
{
  "schema_version": 1,
  "diagnostics": [],
  "unread": [],
  "verdicts": [
    {
      "detail": "884 states; deposit.amount ∈ 1..3, withdraw.amount ∈ 1..3; bounded by state_constraint",
      "file": "examples/bank_account.py",
      "kind": null,
      "model": "small_account_model",
      "name": null,
      "trace": [],
      "verdict": "PASS",
      "warnings": [],
      "checked": {
        "states": 884,
        "domains": {"deposit.amount": ["1", "2", "3"], "withdraw.amount": ["1", "2", "3"]},
        "bounded": true,
        "symmetry": []
      }
    }
  ]
}
```

## In the browser

`javascript/` runs Tanny, Manyan linked in, as WebAssembly in a worker, on
Python files in memory. It does not read TypeScript: that needs Node.js to run
the front-end. Its verdicts and TLA⁺ are the command line's: it is
the same program, and `make test-javascript` checks they agree.

```js
import { check, translate } from "./javascript/index.js";
const { verdicts } = await check(source, { file: "lesson.py" });
```

`make wasm` builds it, with rustup's Rust and its `wasm32-unknown-emscripten`
target (`rustup target add wasm32-unknown-emscripten`), and emcc.

## Architecture

Tanny is organized as a Cargo workspace with five crates (and embeds [Manyan](https://crates.io/crates/manyan) from crates.io):

| Crate | Responsibility |
| --- | --- |
| [`tanny`](https://github.com/soasme/tanny/tree/main/crates/tanny) | Executable entry point; orchestrates checking and formats verdicts and traces. |
| [`tanny-cli`](https://github.com/soasme/tanny/tree/main/crates/tanny-cli) | Command-line interface definitions. |
| [`tanny-frontend`](https://github.com/soasme/tanny/tree/main/crates/tanny-frontend) | Python front-end: static parser and analyzer (checker spec §1–3, §6) built on `ruff_python_parser`. |
| [`tanny-translate`](https://github.com/soasme/tanny/tree/main/crates/tanny-translate) | Translates Python specifications, method bodies, and models into TLA⁺ (checker spec §4–5). |
| [`tanny-ir`](https://github.com/soasme/tanny/tree/main/crates/tanny-ir) | Reads a Temporal IR document, which is what a TypeScript file is read as, and translates its models into TLA⁺ with `Ir.tla`. |

### Translation model

The bullets describe Python. A TypeScript model takes the same steps in `tanny-ir`, with `Ir.tla` in place of `Py.tla`.

- **Method bodies:** Lowered to pure transformations over a record holding state variables and local bindings; loops are lowered to recursive TLA⁺ operators.
- **Obligations:** Invariants, action invariants, assumptions, and temporal properties map directly to TLA⁺ `INVARIANT`, `ASSUME`, and `PROPERTY` clauses. Operational obligations—conformance of a method body to its `Action`, `Ensures`, frame (`Modifies`), return-type `Where`, Python `assert`, and runtime errors—are encoded as tagged `Assert` checks so counterexamples identify the exact failure kind.
- **Refinements:** Translated using a TLA⁺ `INSTANCE` of the abstract specification's module under the declared mapping, verifying initial states, steps, fairness clauses, invariants, and temporal properties individually.

## Development

Clone the repository with its conformance-suite submodule (`tests/temporal-typing`):

```sh
git clone --recursive https://github.com/soasme/tanny.git
cd tanny
```

Common tasks are provided via the `Makefile`:

```sh
make check        # Run formatting, clippy, unit tests, and the conformance suite
make lint         # Run cargo fmt --check and cargo clippy (-D warnings)
make test         # Run cargo test --workspace
make conformance  # Run scripts/conformance.py against Temporal Typing's suite and examples
make release      # Build the release binary
```

To run `tanny` through `uv` against the bundled examples:

```sh
uv run tanny check tests/temporal-typing/examples
```

### Conformance suite

Tanny is tested against [Temporal Typing](https://github.com/soasme/temporal-typing)'s official checker conformance suite (`tests/temporal-typing/tests/checker` and `tests/temporal-typing/examples`, pinned as a Git submodule). [`scripts/conformance.py`](https://github.com/soasme/tanny/blob/main/scripts/conformance.py) verifies every expected verdict and warning against `tanny check --json`.

See [CHANGELOG.md](https://github.com/soasme/tanny/blob/main/CHANGELOG.md) for release history.

## Documentation

- [Manual](https://github.com/soasme/tanny/blob/main/docs/manual.md) — installation, CLI reference, import resolution, verdicts, diagnostic codes, JSON schema, exit codes, and CI setup.
- [Architecture](https://github.com/soasme/tanny/blob/main/docs/architecture.md) — workspace crates, the Python and TypeScript pipelines, translation to TLA⁺ (`Py.tla`, `Ir.tla`, body lowering, tagged `Assert`s, refinements, contracts), and conformance testing.
- [What a PASS Trusts](https://github.com/soasme/tanny/blob/main/docs/trust.md) — each part a verdict passes through (Ruff's parser or the TypeScript front-end, the translation, `Py.tla` or `Ir.tla`, Manyan), file by file, what checks it independently, and what no check covers.
- [Roadmap](https://github.com/soasme/tanny/blob/main/docs/roadmap.md) — where Tanny is going: checking code without annotations, a small property API, more checker features, wider language coverage, and proofs.
- [Checker Specification](https://github.com/soasme/temporal-typing/blob/main/docs/checker.md) — upstream Temporal Typing specification defining what a checker must accept, reject, check, and report.

## Related Projects

- [Temporal Typing](https://github.com/soasme/temporal-typing) — Temporal specification annotations for Python and TypeScript, and the checker specification.
- [Manyan](https://github.com/soasme/manyan) — Fast, embeddable TLA⁺ model checker written in C11.

## License

MIT License. See [LICENSE](https://github.com/soasme/tanny/blob/main/LICENSE) for details.

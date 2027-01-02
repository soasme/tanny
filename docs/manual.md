# Tanny Manual

Tanny is a static model checker for Python and TypeScript specifications written with [Temporal Typing](https://github.com/soasme/temporal-typing). It reads declarations from Python source, or from the Temporal IR document of TypeScript source, without executing user code, translates each `Model` into TLA⁺ with the semantics of its language, and checks it in process with [Manyan](https://github.com/soasme/manyan).

Each command reads Python. A TypeScript file, or a Temporal IR document, is read by `tanny check`, `tanny translate`, `tanny mutate` (a file, not a directory), `tanny mcp` (`check` and `translate`) and `tanny diff`. [Python and TypeScript](#python-and-typescript) lists what each language has.

This manual covers installation, CLI commands and flags, file and import resolution, configuration, verdicts, diagnostics, JSON output, exit codes, and CI integration. For the specification language itself, see Temporal Typing's [Guide](https://github.com/soasme/temporal-typing/blob/main/docs/guide.md), [Semantics](https://github.com/soasme/temporal-typing/blob/main/docs/semantics.md), and [Checker Specification](https://github.com/soasme/temporal-typing/blob/main/docs/checker.md).

## Installation

Prebuilt wheels are published on PyPI for Linux (`x86_64`, `aarch64`) macOS (`arm64`, `x86_64`), and Windows (`x86_64`), supporting Python 3.10 and later. Checking TypeScript also needs Node.js 22 or later and `npm install temporal-typing` in the project: see [`tanny check`](#tanny-check). On Windows a check runs with one worker: `--workers` is accepted and has no effect.

```sh
# Install as a standalone CLI tool with uv
uv tool install tanny

# Or run ephemerally with uvx
uvx tanny check examples/

# Or install into a Python environment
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

When installed into a Python environment, `tanny` is available both as the `tanny` executable and as `python -m tanny`.

### Building from source

Building from source requires Rust 1.98 or later and a C11 compiler (for building the `manyan` crate):

```sh
git clone https://github.com/soasme/tanny.git
cd tanny
cargo build --release
```

The resulting binary is `target/release/tanny`.

## Commands

```text
tanny <COMMAND>

Commands:
  check      Check every model in the files and directories given
  translate  Print the TLA+ a model is checked as
  mcp        Run a Model Context Protocol (MCP) server over stdio
  diff       Name what a check --json report checks less than an earlier one
  skill      Print the agent skill for this version: SKILL.md, or a file it links to
  mutate     [experimental] Plant small bugs in action bodies and name each the specification still passes
  lsp        [experimental] Run a Language Server Protocol (LSP) server over stdio: each Python file's diagnostics as it is edited
  help       Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version

Exit status: 0 when nothing is found, 1 when something is (a FAIL, a mutant that
survives, a check weakened), 2 when Tanny cannot do what it was asked (an
ERROR, a file it cannot read, arguments that are wrong). Each command's
--help names its own.
```

Commands and flags marked `[experimental]` may change in any release: see
[Stability](#stability). Each command's exit codes are in [Exit Codes](#exit-codes).

### Python and TypeScript

Python is read from source with Ruff's parser. TypeScript is read by Temporal Typing's TypeScript front-end, which writes a Temporal IR document that Tanny checks: see [`tanny check`](#tanny-check). The commands and flags that differ:

| | Python | TypeScript |
| --- | --- | --- |
| `check`: verdicts, `--json`, `--quiet`, `--model`, `--workers`, `--simulate`, `--itf`, `--strict`, `--trace`, `--timeout`, `--memory` | yes | yes |
| `check --inductive` | yes | no: `ERROR unsupported`, as a model of a document gives domains by parameter, not by type |
| `check` of code without Temporal Typing | yes: each file is read as it is | yes, with `--plain`: [what it reads](plain.md#typescript) |
| `check --root`, `root` of `[tool.tanny]` | yes | no: TypeScript's compiler finds imports |
| `translate`, `translate --json` | yes | yes |
| `mutate` of a file | yes | yes |
| `mutate` of a directory, the MCP `mutate` tool | yes | no: a directory of TypeScript files mutates nothing |
| `diff` of two `check --json` reports | yes | yes |
| `never-run` lines and `checked.unreached` | yes | no: a statement of a document has no line of its own |
| diagnostics from `tanny lsp` | yes | no |
| `javascript/`, Tanny in WebAssembly | yes | no |

Every other field and exit code is the same.

### `tanny check`

Check every `Model(...)` found in the supplied Python files and directories, TypeScript files and directories, and Temporal IR documents (`.json`). Tanny reads a `.ts` file with Temporal Typing's TypeScript front-end, which type-checks it with TypeScript's compiler and writes it as a Temporal IR document. Tanny runs the command `TANNY_TYPESCRIPT` names; without it, the `node_modules/.bin/temporal-typing` in the nearest directory above the file that has one, else the `temporal-typing` command on `PATH`. That command is the project's own code, as its `npm` dependencies are: check a TypeScript file only in a checkout you would run `npm install` in. A directory gives its Python files, and its TypeScript files that import from `temporal-typing`; hidden directories and `node_modules` are not searched.

Save Temporal Typing's hour clock in a project that has run `npm install temporal-typing` (for TypeScript), and check it:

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

The command line:

```sh
tanny check [OPTIONS] <PATHS>...
```

| Option | Default | Description |
| --- | --- | --- |
| `<PATHS>...` | `paths` of [`[tool.tanny]`](#configuration), else required | One or more Python or TypeScript files or directories to scan, or Temporal IR documents. |
| `--root <DIR>` | `root` of [`[tool.tanny]`](#configuration), else none | Python only. Directory searched for absolute imports before each file's own package root. Repeat to pass multiple roots; searched in the order given. |
| `-m, --model <NAME>` | *(all models)* | Check only models whose variable name equals `<NAME>`. Repeat to select multiple models. |
| `--json` | `false` | Print verdicts and top-level diagnostics as JSON to stdout instead of human-readable text. |
| `-q, --quiet` | `false` | Suppress `PASS` lines in human-readable text output (no effect with `--json`). |
| `--workers <N>` | `workers` of [`[tool.tanny]`](#configuration), else `1` | Number of worker processes expanding states in each check. |
| `--itf <DIR>` | *(none)* | Also write each `FAIL`'s trace to `DIR` in ITF: see [ITF traces](#itf-traces). |
| `--simulate <BEHAVIORS>` | *(off)* | Check this many random behaviors instead of every state: see [Simulation](#simulation). |
| `--depth <STEPS>` | `100` | With `--simulate`, the steps in each behavior. |
| `--seed <SEED>` | *(random)* | With `--simulate`, the seed the behaviors are chosen by. The verdict names the seed used, so a run can be repeated. |
| `--trace <FILE>` | *(none)* | Experimental. Check that a trace of the implementation, its states in `FILE`, is a behavior of each model, instead of checking the model: see [Trace validation](#trace-validation). Not with `--simulate`. |
| `--strict` | `strict` of [`[tool.tanny]`](#configuration), else `false` | Where TLC's answer is not TLA⁺'s, check with TLA⁺'s: see [Strict answers](#strict-answers). |
| `--inductive` | `false` | Experimental. Check that the invariants are inductive within the model's domains, instead of checking the reachable states: see [Inductive invariants](#inductive-invariants). Not with `--simulate` or `--trace`. |
| `--timeout <SECONDS>` | *(none)* | Experimental. Stop each run of the checker after this many seconds: see [Time and memory limits](#time-and-memory-limits). |
| `--memory <SIZE>` | *(none)* | Experimental. Stop each run of the checker when it holds this much memory, as `500M` or `2G`: see [Time and memory limits](#time-and-memory-limits). |

Examples:

```sh
# Check an entire directory of specifications
tanny check examples/

# Resolve imports from src/ while checking specs under tests/specs/
tanny check --root src/ tests/specs/

# Check two specific models quietly with 4 workers
tanny check -q --workers 4 -m spec_model -m impl_model examples/die_hard.py

# Produce JSON for downstream tooling
tanny check --json examples/

# A model too large to check whole: 10000 random behaviors of 50 steps
tanny check --simulate 10000 --depth 50 examples/two_phase_commit.py

# Whether the states the implementation logged are a behavior of the model
tanny check -m impl_model --trace run.ndjson examples/die_hard.py

# Whether the invariants are inductive within the model's domains (Python only)
tanny check --inductive examples/mutex.py

# Integers past 2**31 - 1, as TLA⁺ has them
tanny check --strict tests/regress/strict.py

# TypeScript: a file, with the options above; a directory gives its .ts files too
tanny check -m implModel --workers 4 specs/die_hard.ts
tanny check --simulate 10000 --depth 50 specs/
```

A `FAIL` prints the trace that reaches the violation, in the file's language and names (these are Temporal Typing's `examples/die_hard.py` and `typescript/examples/die_hard.ts`):

```python file=specs/die_hard.py
from dataclasses import dataclass
from typing import Annotated, Protocol

from temporal_typing import Action, Init, Invariant, Model, State, prime, spec


@spec(
    init=Init(lambda s: s.small == 0 and s.big == 0),
    type_ok=Invariant(lambda s: 0 <= s.small <= 3 and 0 <= s.big <= 5),
    not_solved=Invariant(lambda s: s.big != 4),
)
class DieHardSpec(Protocol):
    small: State[int]
    big: State[int]

    def fill_small(self) -> Annotated[None, Action(lambda s: prime(s.small) == 3)]: ...

    def fill_big(self) -> Annotated[None, Action(lambda s: prime(s.big) == 5)]: ...

    def empty_small(self) -> Annotated[None, Action(lambda s: prime(s.small) == 0)]: ...

    def empty_big(self) -> Annotated[None, Action(lambda s: prime(s.big) == 0)]: ...

    def pour_small_to_big(
        self,
    ) -> Annotated[
        None,
        Action(lambda s: prime(s.small) == s.small - min(s.small, 5 - s.big) and prime(s.big) == s.big + min(s.small, 5 - s.big)),
    ]: ...

    def pour_big_to_small(
        self,
    ) -> Annotated[
        None,
        Action(lambda s: prime(s.big) == s.big - min(s.big, 3 - s.small) and prime(s.small) == s.small + min(s.big, 3 - s.small)),
    ]: ...


@spec(
    type_ok=Invariant(lambda s: 0 <= s.small <= 3 and 0 <= s.big <= 5),
    not_solved=Invariant(lambda s: s.big != 4),
)
@dataclass
class DieHard:
    small: State[int] = 0
    big: State[int] = 0

    def fill_small(self) -> Annotated[None, Action()]:
        self.small = 3

    def fill_big(self) -> Annotated[None, Action()]:
        self.big = 5

    def empty_small(self) -> Annotated[None, Action()]:
        self.small = 0

    def empty_big(self) -> Annotated[None, Action()]:
        self.big = 0

    def pour_small_to_big(self) -> Annotated[None, Action()]:
        poured = min(self.small, 5 - self.big)
        self.small -= poured
        self.big += poured

    def pour_big_to_small(self) -> Annotated[None, Action()]:
        poured = min(self.big, 3 - self.small)
        self.big -= poured
        self.small += poured


spec_model = Model(DieHardSpec)
impl_model = Model(DieHard)
```

```sh
tanny check -m impl_model specs/die_hard.py
```

```text
FAIL specs/die_hard.py::impl_model  invariant not_solved at specs/die_hard.py:41
    1. init: small=0, big=0
    2. fill_big() at specs/die_hard.py:51: big=5
    3. pour_big_to_small() at specs/die_hard.py:65: small=3, big=2
    4. empty_small() at specs/die_hard.py:54: small=0
    5. pour_big_to_small() at specs/die_hard.py:65: small=2, big=0
    6. fill_big() at specs/die_hard.py:51: big=5
    7. pour_big_to_small() at specs/die_hard.py:65: small=3, big=4
```

```ts file=specs/die_hard.ts
import { action, init, invariant, Model, prime, spec, type State } from "temporal-typing";

@spec({
  init: init((s: DieHardSpec) => s.small === 0 && s.big === 0),
  typeOk: invariant((s: DieHardSpec) => 0 <= s.small && s.small <= 3 && 0 <= s.big && s.big <= 5),
  notSolved: invariant((s: DieHardSpec) => s.big !== 4),
})
export abstract class DieHardSpec {
  small!: State<number>;
  big!: State<number>;

  @action((s: DieHardSpec) => prime(s.small) === 3)
  fillSmall!: () => void;

  @action((s: DieHardSpec) => prime(s.big) === 5)
  fillBig!: () => void;

  @action((s: DieHardSpec) => prime(s.small) === 0)
  emptySmall!: () => void;

  @action((s: DieHardSpec) => prime(s.big) === 0)
  emptyBig!: () => void;

  @action(
    (s: DieHardSpec) =>
      prime(s.small) === s.small - Math.min(s.small, 5 - s.big) && prime(s.big) === s.big + Math.min(s.small, 5 - s.big),
  )
  pourSmallToBig!: () => void;

  @action(
    (s: DieHardSpec) =>
      prime(s.big) === s.big - Math.min(s.big, 3 - s.small) && prime(s.small) === s.small + Math.min(s.big, 3 - s.small),
  )
  pourBigToSmall!: () => void;
}

@spec({
  typeOk: invariant((s: DieHard) => 0 <= s.small && s.small <= 3 && 0 <= s.big && s.big <= 5),
  notSolved: invariant((s: DieHard) => s.big !== 4),
})
export class DieHard {
  small: State<number> = 0;
  big: State<number> = 0;

  @action()
  fillSmall(): void {
    this.small = 3;
  }

  @action()
  fillBig(): void {
    this.big = 5;
  }

  @action()
  emptySmall(): void {
    this.small = 0;
  }

  @action()
  emptyBig(): void {
    this.big = 0;
  }

  @action()
  pourSmallToBig(): void {
    const poured = Math.min(this.small, 5 - this.big);
    this.small -= poured;
    this.big += poured;
  }

  @action()
  pourBigToSmall(): void {
    const poured = Math.min(this.big, 3 - this.small);
    this.big -= poured;
    this.small += poured;
  }
}

export const specModel = new Model(DieHardSpec);
export const implModel = new Model(DieHard);
```

```sh
tanny check -m implModel specs/die_hard.ts
```

```text
FAIL specs/die_hard.ts::implModel  invariant notSolved at specs/die_hard.ts:39
    1. init: small=0, big=0
    2. fillBig() at specs/die_hard.ts:51: big=5
    3. pourBigToSmall() at specs/die_hard.ts:73: small=3, big=2
    4. emptySmall() at specs/die_hard.ts:56: small=0
    5. pourBigToSmall() at specs/die_hard.ts:73: small=2, big=0
    6. fillBig() at specs/die_hard.ts:51: big=5
    7. pourBigToSmall() at specs/die_hard.ts:73: small=3, big=4
```

#### Strict answers

Tanny checks with [Manyan](https://github.com/soasme/manyan), whose answers by default are those of TLC and SANY, so that a model means what it means to the TLA⁺ tools. Where TLC's answer is not what TLA⁺ defines, `--strict` asks for TLA⁺'s, as Manyan's reference semantics, `manyan-sem`, decides it: Manyan's manual lists each difference under "TLA⁺ or TLC: -strict". One that matters to a Python model is the size of an integer. TLC holds integers up to 2**31 - 1 and stops with an overflow error past it, which Tanny reports as `ERROR unsupported`; with `--strict`, integers go on to 480 bits, past which is the same error. This model's `n` starts two below TLC's largest integer and grows by one, and `--strict` checks it:

```python file=specs/strict.py
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(positive=Invariant(lambda s: s.n > 0))
@dataclass
class Grower:
    n: State[int] = 2**31 - 2

    def grow(self) -> Annotated[None, Action()]:
        self.n = self.n + 1


model = Model(Grower, check_deadlock=False, state_constraint=lambda s: s.n < 2**31 + 2)
```

```sh
tanny check specs/strict.py
```

```text
ERROR specs/strict.py::model  unsupported: an integer past what TLA⁺ holds: manyan version 0.35.2 Error: Overflow when computing 2^31 Error: The error occurred when TLC was evaluating the nested expressions at the following positions:
```

```sh
tanny check --strict specs/strict.py
```

```text
PASS specs/strict.py::model  4 states; bounded by state_constraint
```

```ts file=specs/strict.ts
import { action, invariant, Model, spec, type State } from "temporal-typing";

@spec({ positive: invariant((s: Grower) => s.n > 0) })
export class Grower {
  n: State<number> = 2147483646;

  @action()
  grow(): void {
    this.n = this.n + 1;
  }
}

export const model = new Model(Grower, { checkDeadlock: false, stateConstraint: (s: Grower) => s.n < 2147483650 });
```

```sh
tanny check specs/strict.ts
```

```text
ERROR specs/strict.ts::model  unsupported: an integer past what TLA⁺ holds: manyan version 0.35.2 Error: TLC can't handle a number this big. 2147483650
```

```sh
tanny check --strict specs/strict.ts
```

```text
PASS specs/strict.ts::model  4 states; bounded by state_constraint
```

`--strict` changes only what Manyan answers; Tanny's translation of the model is the same. A `PASS` under it is the answer TLA⁺ gives, which TLC may not.

#### ITF traces

`--itf DIR` writes the trace of each `FAIL` whose values are Temporal IR
values (`steps` in the JSON) to `DIR/<file>.<model>.itf.json`, in the
Informal Trace Format of Apalache and Quint ([ADR-015](https://apalache-mc.org/docs/adr/015adr-trace.html)),
which the ITF trace viewer and the Rust `itf` crate read. Each state holds
the model's variables, and, as Quint's `--mbt` writes them,
`mbt::actionTaken`, the action taken into it (`init` for the first), and
`mbt::nondetPicks`, each parameter of the model's actions, `Some` its
argument where this step took one, else `None`: a model-based test, as
Quint Connect's, drives the implementation by them. A lasso's `back to
state N` is the trace's `loop`, `N - 1`.

| Value | ITF |
| --- | --- |
| `int` | `{"#bigint": "3"}` |
| `bool`, `str` | itself |
| `list`, `tuple[T, ...]` | a JSON list |
| `set`, `frozenset` | `{"#set": [...]}` |
| `dict` | `{"#map": [[key, value], ...]}` |
| a model value, `Proc('p1')` | its name, `"p1"` |
| `None` | `{"tag": "None", "value": {}}`, as Quint's |
| a value of a union type, `int \| None` | the value as its own type gives it |

#### Time and memory limits

`--timeout` and `--memory` bound a check that may be too large, as in CI:

```sh
tanny check --timeout 600 --memory 3G specs/
```

A model stopped at a limit has no verdict: `ERROR` with the kind `timeout`
or `memory`, and exit code `2`. Each limit holds for one run of the checker,
and a model may take more than one, as a function's contract and then the
model that calls it. A size is bytes, or a whole number with `K`, `M` or
`G`, of 1024. To look for a violation in a model too large to check whole,
see [Simulation](#simulation).

#### Simulation

A model whose states are too many to check them all may still have a
violation a short walk reaches. `--simulate N` checks `N` random
behaviors instead, each of `--depth` steps from an initial state, as
TLC's and Manyan's `-simulate`:

```text
FAIL examples/die_hard.py::impl_model  invariant not_solved at examples/die_hard.py:55
    1. init: small=0, big=0
    2. fill_big() at examples/die_hard.py:65: small=0, big=5
    3. pour_big_to_small() at examples/die_hard.py:79: small=3, big=2
    4. empty_small() at examples/die_hard.py:68: small=0, big=2
    5. fill_small() at examples/die_hard.py:62: small=3, big=2
    6. empty_small() at examples/die_hard.py:68: small=0, big=2
    7. pour_big_to_small() at examples/die_hard.py:79: small=2, big=0
    8. fill_big() at examples/die_hard.py:65: small=2, big=5
    9. pour_big_to_small() at examples/die_hard.py:79: small=3, big=4
INCONCLUSIVE examples/mutex.py::mutex_model  no violation in 2000 behaviors of 30 steps, seed 7; request.p ∈ {Proc('p1'), Proc('p2'), Proc('p3')}, acquire.p ∈ {Proc('p1'), Proc('p2'), Proc('p3')}, release.p ∈ {Proc('p1'), Proc('p2'), Proc('p3')}; properties unchecked
```

A violation a behavior meets is a `FAIL`, as a check finds it, with
that behavior as its trace: a random walk, not the shortest way to the
violation; `tanny check` without `--simulate` finds that, where the
states are few enough. Where no behavior meets one, the verdict is
`INCONCLUSIVE`, not `PASS`: the states no behavior reached may hold one.
It names the behaviors, their steps and the seed, then the domains,
constraint and contracts a `PASS` names, and has no `checked` for
`tanny diff` to compare: against a `PASS`, `tanny diff` names it as
checked less.

A simulation checks the invariants, action invariants, assumptions,
deadlock, and what action bodies do (`conformance`, `assertion`,
`runtime`, `precondition`). It does not check temporal properties or
`Cover`s, which a behavior cut at its depth decides neither of, and the
verdict says so (`properties and covers unchecked`). The contract of a
function calls are taken by (`by_contract=[f]`) is checked whole first,
as without `--simulate`. Nor does it name actions never taken or lines
never run. The same seed, model and options give the same behaviors.

#### Trace validation

A model checked says what the implementation may do; whether it does
what the model says is another question, which a trace of it answers,
as MongoDB, Azure CCF and etcd check their systems' logs against their
specs. `--trace FILE` takes the states the implementation logged as it
ran, and checks that the model has a behavior with those states, by
Manyan's `-validateTrace`:

```text
$ cat run.ndjson
{"small": 0, "big": 0}
{"big": 5}
{"small": 3, "big": 2}
{"big": 4}
$ tanny check -m impl_model --trace run.ndjson examples/die_hard.py
FAIL examples/die_hard.py::impl_model  trace: no step of the model from the trace's first 3 states reaches its state 4, big=4
    1. init: small=0, big=0
    2. fill_big() at examples/die_hard.py:65: small=0, big=5
    3. pour_big_to_small() at examples/die_hard.py:79: small=3, big=2
```

`FILE` is ndJSON, a state a line, or one JSON array of them. Each state
is an object of some of the model's variables, by their names in the
source, or none: `{}` is any state a step reaches. A value is in
Temporal IR, as a `FAIL`'s `steps` give it in the JSON (`{"set": [1, 2]}`,
`{"map": [[1, {"model": ["Proc", "p1"]}]]}`, `null` for `None`), and must
be one of its variable's type. A field from `#` on, or of a name with
`::`, as ITF's `#meta` and Quint's `mbt::actionTaken`, is no variable.
The first state may name the trace's version, `"#temporal_trace": 0`
(temporal-typing docs/ir.md §10-11); one that names none is of version
0; one of another version is an `ERROR` of kind `bad-trace`.

The first state must be an initial state of the model, and each state
after it a step of an action from the one before: a state logged twice
in a row is a step only where an action leaves the state as it was. The
actions take their arguments from the model's domains, so a step with
an argument outside them is no step of the model; the `FAIL` names the
domains. The model's invariants, properties, constraints and symmetry
are not applied: a trace is checked against the behaviors, past any
bound the model sets for checking.

The verdict is `PASS` where the model has such a behavior, else `FAIL`
of kind `trace`: where its first state is no initial state, `no initial
state is the trace's state 1, ...`; else the behavior of the model with
the trace's longest prefix of states, as its trace, and the trace's next
state, which no step from it reaches. A model whose own steps fail on
the way, as a `runtime` error in an action from a state of the trace,
has that `FAIL`. A trace Tanny cannot read, or with a value of the wrong
type for its variable, is an `ERROR` of kind `bad-trace`.

#### Inductive invariants

A `PASS` says that the invariants hold in the states reached within the
model's bounds. `--inductive` asks a different question, as Veil's
`#check_invariants` and TLC's `Init == TypeOK /\ Inv` do: are the
invariants *inductive*? They are when they hold in every initial state, and
every step from any state where they hold, reachable or not, leads to a
state where they hold again. An inductive invariant holds in every
reachable state however long the behavior, not only within a bound; one
that holds but is not inductive needs a stronger invariant beside it, which
is what a proof of it would need too.

Tanny checks it within the model's domains, with no other engine than the
check's own: it checks the initial states; then it takes every state of the
variables' types within the domains, evaluates the invariants in each, in
the order the specification declares them, and from each state where they
all hold takes every step of every action, which must leave each invariant
holding.

```python file=specs/flip.py
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(
    non_negative=Invariant(lambda s: s.x >= 0),
    zero_or_two=Invariant(lambda s: s.x in (0, 2)),
)
@dataclass
class Flip:
    x: State[int] = 0

    def flip(self) -> Annotated[None, Action()]:
        self.x = 2 - self.x


inductive = Model(Flip, invariants=["zero_or_two"], domains={int: range(-1, 4)})
not_inductive = Model(Flip, invariants=["non_negative"], domains={int: range(-1, 4)})
```

```sh
tanny check --inductive specs/flip.py
```

```text
PASS specs/flip.py::inductive  inductive within int ∈ -1..3; 2 states
FAIL specs/flip.py::not_inductive  induction non_negative at specs/flip.py:8: not inductive within int ∈ -1..3: a step from a state of the domains where the invariants hold breaks it
    1. in the domains: x=3
    2. flip() at specs/flip.py:15: x=-1
```

`--inductive` reads Python only: a TypeScript model is `ERROR unsupported`.

`x` is only ever 0 or 2, so `tanny check` passes both models, but
`non_negative` is not inductive: from `x=3`, a state where it holds, `flip`
steps to -1. The `FAIL` of kind `induction` is that step, a
*counterexample to induction*: its first state, `in the domains`, is any
state of the domains where the invariants hold, which no behavior may
reach. Strengthen the invariant until no such step is left, as
`zero_or_two` does; `tanny check` without `--inductive` says whether the
state is reachable, a bug of the model. An initial state that breaks an
invariant is a `FAIL invariant`, as without `--inductive`.

A variable ranges over every value of its type that the model's domains
give, as an action's parameter does ([checker.md §6](https://github.com/soasme/temporal-typing/blob/main/docs/checker.md)):

| Type | Values |
| --- | --- |
| `int`, `str`, a `ModelValue` subclass, a type variable, an alias | the model's domain for it: `domains={int: range(-1, 4)}` |
| `bool`, `None`, a `Literal` | each of its values |
| `T \| U` | the values of each |
| `set[T]`, `frozenset[T]` | every set of `T`'s values |
| `dict[K, V]` | every dict of `K`'s values to `V`'s, of any set of keys |

A type with no domain is an `ERROR` of kind `missing-domain`, and a
`list` or `tuple`, whose length has no bound, is `unsupported`: Tanny does
not make up a domain. Neither is a model of a contract, nor one of a
Temporal IR document or TypeScript file, whose models give domains by
parameter, not by type. A variable's `Where` is an invariant of the
check, held in the states taken and kept by each step.

The verdict is a claim within the domains only. A `PASS` names them
(`inductive within int ∈ -1..3`) and counts the states of the domains the
invariants hold in; a state outside them, as `x=7` above, is not taken
as a first state, so a step from it is not checked. A step that leaves
the domains is checked all the same: the invariants must hold where it
goes.

A type holds states the specification never has: `dict[K, int]` holds
`{}`, where `s.d[K("a")]` raises `KeyError`. An invariant that raises in a
state of the domains is a `FAIL runtime` (`an invariant raises in a state
of the domains`), with that state. Declare an invariant that rules the
state out before the one that raises, `K("a") in s.d`: each invariant is
evaluated only where the ones before it hold. A step that fails from a
state where they hold, as an action's `assert`, is that `FAIL`, from a
state that may be unreachable.

The check does not apply `state_constraint`, `action_constraint` or
`Symmetry`, which bound the search of what is reachable, and does not check
deadlock. It checks the invariants the model selects, the variables'
`Where`s, and what action bodies do; not temporal properties, action invariants,
refinements or `Cover`s, which are of behaviors, and the `PASS` says so
(`properties and covers unchecked`). It has no `checked` for `tanny diff`
to compare. The contract of a function calls are taken by is checked whole
first, as without `--inductive`.

#### Checking your own code

`tanny check FILE` reads each Python file as it is: one that imports
`temporal_typing` and declares a model is a specification, and any other a
module of code, with the [annotations](plain.md#annotations) it carries,
`[experimental]`, whose verdict lines say `(extracted)`. `--plain`, which chose
this before, is accepted and changes nothing for Python. A `.ts` file is
checked as a TypeScript specification, and with `--plain` read as code, as
[TypeScript](plain.md#typescript) says, refusing one that imports
`temporal-typing`; a directory gives its Python files only:

```python file=specs/take.py
free = 2


def take():
    global free
    if free == 0:
        return
    free -= 1
    assert free >= 0
```

```sh
tanny check specs/take.py
```

```text
PASS specs/take.py::take (extracted)  3 states
```

```ts file=specs/take.ts
let free = 2;

export function take() {
  if (free === 0) return;
  free -= 1;
  if (free < 0) throw new Error("free is negative");
}
```

```sh
tanny check --plain specs/take.ts
```

```text
PASS specs/take.ts::take  3 states
```

The module's values that can change are the state, and its public functions
are the actions: every one, whether it uses the state or not. One that uses
none and whose hints give no values to call it with is not checked, and the
verdict warns `not-checked`. Tanny checks every state the calls reach, in any order, from the
values the module binds. A call that changes nothing is not a step. A
reachable `assert` that fails, or a `raise`, is `FAIL assertion`, with the
calls that lead to it. Deadlock is not checked.

`name = always(P)` in an `if TYPE_CHECKING:` block, with `from tanny import
always` there, is a property every state reached must keep: `FAIL invariant`
names the one that breaks. With `prime` imported too, `P` may read `prime(x)`
and is of every step: `FAIL action-invariant`. `eventually`,
`always(eventually(P))`, `eventually(always(P))` and `leads_to` are properties
over time, `FAIL property`, and `fair(f)` or `strong_fair(f)` on a line of its
own is the fairness they assume. The block never runs.

- A state variable is bound once to a value written out, as `0`, `[]` or
  `set()`. Its type is the value's, or its hint: `owner: str | None = None`.
- A helper (`_name`) may omit its return hint and parameter hints; types are
  inferred and specialized at each call site (recursive helpers need a return
  hint). Helpers with keyword-only parameters, defaults, `*args`/`**kwargs`,
  or decorators are refused.
- An action's parameters take every value of their hint: `bool`, `Literal`,
  and unions of them with `None`; or, of a module function, the values its
  opening guard `if p not in C: return` leaves ([plain.md](plain.md)).
  `--inferred` shows what was read: state, initial values, each action's
  domains, guards and updates, with their lines.
- A plain class (no base other than `object`) is checked as its own model:
  attributes set in `__init__(self)` are state, immutable class attributes
  are constants, public methods are actions, and private `_` methods are pure
  helpers. Class methods may not touch module state.
- Module objects (`bank = Bank()`) of a plain class defined earlier in the
  module expand each `__init__` attribute into module state. Module functions
  and `always(...)` properties may read `bank.attr` (and `prime(bank.attr)`
  in step properties) and call pure `bank._helper(...)` methods; calling a
  state-changing method in a property is refused.
- Plain `Enum` subclasses (`class Color(Enum):`) declare distinct members
  from immutable literals or `auto()`. Members work in state, collections,
  action parameters, classes, module objects, and properties, with `==`,
  `!=`, `is`, `is not`, `in`, and truthiness. Aliases, methods, ordering,
  and `IntEnum`/`StrEnum`/`Flag`/`IntFlag` are refused.
- `match`/`case` statements support value, singleton (`None`/`True`/`False`
  by identity), capture/wildcard/`as`, OR, sequence (with `*rest`), and
  mapping (with `**rest`) patterns, plus guards. Class patterns, binding a
  `global` in a pattern, and bool/sequence/mapping patterns over unknown or
  mixed union types are refused.
- `@dataclass` subclasses declare record value types (data-only) or classes
  with defaults (`field(default=..., default_factory=list|set|dict|frozenset)`),
  value equality (`==`, `!=`), and `frozen=True` (refusing field assignment
  and allowing hashing when fields are immutable). Options like `eq=False`,
  `order=True`, `init=False`, `slots=True`, and mutable bare defaults are
  refused.
- `typing.NamedTuple` subclasses declare immutable tuple-backed record types
  supporting attribute access, indexing, unpacking, sequence `match`/`case`,
  slicing, concatenation, repetition, `len`, `in`, `index`, `count`, tuple
  equality, immutable bare defaults, and hashing when field types are
  immutable. Methods, decorators, extra bases, mutable defaults, and field
  or index assignment are refused.
- A module binds names to values written out or plain class objects, defines
  functions, plain classes, `@dataclass` subclasses, `typing.NamedTuple`
  subclasses, and plain `Enum` subclasses, and imports. Anything else it runs
  at import is `unsupported`,
  as are imports of your own modules, inheritance, other decorators, and a
  function that reaches names by `globals()`, `exec` or `setattr`.
- A list, set or dict that two names share is refused, as everywhere.

`--replay` runs the original program after each `FAIL assertion`, `FAIL
runtime` or `FAIL property` that a loop breaks, only when asked: it calls the
trace's functions in order and shows the values each changes. Of an assertion
or a runtime failure it shows the failing line, and ends with `reproduced`, only
where the exception is the trace's and, of an assertion, on its line. Of a
property it runs the calls up to the loop, then the loop once, and ends with
`reproduced: state N repeats` where the program holds the values of state N
again. Else it ends with `not reproduced` and what differed, with exit status
2. It replays a Python file read as code, with `python3`, and a TypeScript
module with `--plain`, with `node`: a specification is refused. It runs the
module's code at import.

[docs/plain.md](plain.md) gives the whole contract.

### `tanny translate`

Emit the generated TLA⁺ modules and `Main.cfg` configuration for a single model:

```sh
tanny translate [--root <DIR>] <PATH> <MODEL>
```

| Argument / Option | Description |
| --- | --- |
| `<PATH>` | Python or TypeScript file, or Temporal IR document, defining the model. |
| `<MODEL>` | Variable name of the `Model(...)` to translate. |
| `--root <DIR>` | Directory searched for absolute imports before the file's own package root. May be repeated. `root` of [`[tool.tanny]`](#configuration) when not given. |

`tanny translate` writes each module (`Main.tla`, plus any refined abstract specification modules) and `Main.cfg` to stdout separated by TLA⁺ comments (`\* Main.tla`, `\* Main.cfg`). If the model is not found or has frontend or translation errors, diagnostics are written to stderr and `tanny` exits with status `2`.

Note that the emitted `Main.tla` of a Python file extends the built-in `Py` prelude module (`crates/tanny-translate/src/Py.tla`), which defines Python-compatible operators (`PyDiv`, `PyMod`, `PyIx`, `PySlice`, etc.). That of a TypeScript file extends `Ir` (`crates/tanny-ir/src/Ir.tla`), which defines the operators of the Temporal IR (`IrIn`, `IrDivFloor`, `IrAt`, etc.).

The first lines of the hour clock's TLA⁺:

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

### `tanny mcp`

Run Tanny as a [Model Context Protocol (MCP)](https://modelcontextprotocol.io/) server over newline-delimited JSON-RPC 2.0 on standard input and output:

```sh
tanny mcp
```

Example MCP client configuration:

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

The server exposes three tools whose `structuredContent` is the same report as `--json`:

- `check`: `paths` (Python and TypeScript), with optional `root`, `models`, `workers`, and `simulate`, `depth` and `seed` (see [Simulation](#simulation)).
- `translate`: `path` (Python or TypeScript), with optional `root` and `model`.
- `mutate`: `path` (Python only), with optional `root`, `model`, and `max`.

### `tanny lsp`

Run Tanny as a [Language Server Protocol](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/)
(LSP 3.17) server over standard input and output, so an editor shows the
front-end's [diagnostics](#diagnostics) of a Python file as you type:

```sh
tanny lsp
```

Each time a Python file is opened, changed or saved, the server reads it
as `tanny check` does, from the editor's text rather than the file on
disk (and the text of the other files open, where it imports them), and
publishes the errors and warnings that `tanny check --json` lists under
`diagnostics` for that file. Each diagnostic covers its line from the
place it names to the end of that line. It checks no model: a `FAIL` and
the warnings of a check, such as `never-taken`, come only from `tanny check`.
Imports are found by the `root` of the [`[tool.tanny]`](#configuration)
nearest the file, as `tanny check` run in the file's directory finds it; a
wrong table is an error on the file's first line. It reads Python only. A TypeScript
file gets no diagnostics, as Tanny reads it by running Temporal Typing's
TypeScript front-end on the file on disk: `tanny check --json` lists its
diagnostics, and an editor can run that on save.

Neovim (0.11 or later), in `init.lua`:

```lua
vim.lsp.config('tanny', {
  cmd = { 'tanny', 'lsp' },
  filetypes = { 'python' },
  root_markers = { 'pyproject.toml' },
})
vim.lsp.enable('tanny')
```

Helix, in `languages.toml`: list `tanny` with the Python servers you use
already, as the list replaces Helix's own.

```toml
[language-server.tanny]
command = "tanny"
args = ["lsp"]

[[language]]
name = "python"
language-servers = ["tanny", "pylsp"]
```

Any other editor that speaks LSP over stdio: run `tanny lsp` (or `uvx
tanny lsp`) for Python files. The server takes full-text synchronization
and needs nothing from `initialize`.

### `tanny diff`

A specification can be weakened and still PASS. `tanny diff` reads two
`tanny check --json` reports, an earlier and a later one, and names each
model that passed in the earlier one and is checked less in the later one:

```sh
tanny diff base.json head.json
```

```text
specs/bank_account.py::small_account_model  deposit.amount lost 2, 3
specs/bank_account.py::small_account_model  bounded by state_constraint now
specs/bank_account.py::small_account_model  deadlock unchecked now
specs/bank_account.py::small_account_model  drops invariant non_negative
specs/bank_account.py::small_account_model  adds requires to withdraw
specs/bank_account.py::small_account_model  changes ensures of deposit
```

It names a model that is no longer checked or no longer passes, a domain
value that is gone, a `state_constraint` or `Symmetry` that is new, a
function trusted now (`trusts f now`, an `Opaque()` one), a new warning, and lines no reachable state runs now (`never runs specs/a.py:12
now`). Lines are compared by number, so these are named only when there
are more of them than before: an edit that only moves lines names none.

It names, too, what the specification itself checks less, from each
clause in `checked.clauses` (see [JSON Output](#json-output)):

- `deadlock unchecked now`: `check_deadlock=False` where it was checked.
- `drops <kind> <name>`: a clause no longer checked, deleted or left out of
  `Model(invariants=[...])` or `Model(properties=[...])`, as `drops
  invariant small`; `drops action withdraw` for an action no longer taken,
  left out of `Model(actions=[...])`, and not each clause or domain of
  it.
- `changes <kind> of <action>`: a clause edited, as `changes ensures of
  bump`, `changes invariant small` or `changes state_constraint`;
  `changes action withdraw` for an action's predicate or body edited.
- `changes <kind> <name> (now <new name>)`: a clause renamed and edited.
- `changes helper <function>`, `changes global <constant>`, `changes pure
  <operator>`: what clauses or action bodies read, edited, named once
  however many read it.
- `changes constant <name>`: a constant's value changed, as the model's
  `constants` gives it or, where it gives none, its default.
- `adds <kind> to <action>`: a precondition new, which narrows what is
  checked: a `Requires`, or a parameter's `Where`, of an action or of a
  function taken by contract (`adds where amount to withdraw`); an `Init`,
  a `Fairness` or an `action_constraint` new. A new part of a trusted
  function's contract, `Ensures` or its result's `Where`, is named too: it
  is assumed, not checked.

A clause is matched by its kind, its name and the action or function it
belongs to, then compared by a digest of its source normalized: of a
Python clause, its syntax tree, with no place in the file and its
lambda's parameters numbered; of a Temporal IR clause, its expression as
canonical JSON, with no place. So layout, comments, a lambda's parameter
renamed or a lambda moved into a function of its own change nothing. The
digest holds, too, what the clause reads, transitively and each once
however the calls cycle, by name: of Python, each module constant,
function and `Pure` operator, resolved as the translation resolves the
name; of Temporal IR, each operator and function it applies. Each of those
is a clause of its own, `global`, `helper` or `pure`, with a digest of its
own source: so `N = 3` made `N = 30` names `changes global specs.limits.N`,
and a helper edited names `changes helper specs.limits.room`, once, not
each clause that reads it. An action's digest is of its `Action`
predicate and its body, which an invariant, a `Cover` or a refinement
checks. A refinement's digest holds what the specification refined
checks.

A clause renamed, its digest now another name's of the same kind and the
same action or function, checks no less, and is not named. Renamed and
edited, where it is the one name of its kind and owner gone and the one
new, it is named changed, with its new name. A function none of whose clauses is
left, as one no longer called or one whose calls its body now runs, not
its contract, is not named either, nor are its domains: the calls checked
by its contract are gone. A clause that only checks more is not named: an
`Invariant`, `ActionInvariant`, `Property`, `Ensures` or `Cover` added, or
a `Requires` dropped; neither is a helper, global or operator no longer
read, as the clause that read it is named. A report of Tanny 0.7.0 or
older records no clauses and no constants: against one, none of these is
named. Digests are compared only between reports whose `checked.digests`
is the same: those of Tanny 0.8.0 and older are version 1, and this one's
2. Against a report of another, no clause is compared, and `tanny diff`
says so on stderr: check the base again with the same Tanny.

It exits `0` when there is nothing to name, `1` when there
is, and `2` when a report cannot be read. In CI, check the base branch and
the pull request each with `--json`, then diff the two reports, so a
review sees what the pull request stopped checking.

### `tanny mutate`

Experimental: see [Stability](#stability).

A PASS says the code satisfies the specification. It does not say the
specification constrains the code: an invariant that holds of almost any
state passes almost any body. `tanny mutate` measures how much the
specification constrains the code. It plants small bugs in the action
bodies of each model that passes, checks each mutated model as `tanny
check` would, and names each mutant the specification still passes. It
is mutation testing, with the specification as the test suite:

```sh
tanny mutate specs/
tanny mutate specs/bounded_queue.py ring_buffer_model
tanny mutate --max 50 --json specs/
```

Here the invariant holds of any counter, so no bug in `tick` is found. A TypeScript file is mutated the same way, and each mutant is shown as TypeScript would write it:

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

#### Acting on a survivor

A survivor is a change of behaviour that no clause notices. For each:

- **Strengthen a clause** the mutant breaks in spirit: an `Invariant`
  that bounds a variable, or ties two together (`size == len(items)`).
- **Say what the action does.** An `Action(lambda s, ...: ...)`
  predicate, an `ActionInvariant`, or an `Ensures` on the result
  constrains each step, not only the states it reaches: a deleted
  statement that leaves the state as it was passes every invariant, and
  fails a predicate that says what the state becomes.
- **Accept it** as an equivalent mutant: one that does not change what
  the action does, as a search that starts one later and still finds the
  same answer, or a `<` that gives what `<=` does on every value the
  code can meet. No check can kill it.

#### Limits

- A Temporal IR document, or a TypeScript file read as one, is mutated in
  its IR: the same bugs, planted in the document's action and function
  bodies, each mutated document checked as `tanny check` checks it. IR
  statements have no line of their own, so a mutant is placed at the
  nearest line the document gives, most often the action's, and shown
  as its language would write it, about. No IR line is marked never-run:
  only a mutant of an action no reachable state takes is. A directory is
  read as Python: `tanny mutate` of a directory of TypeScript files names
  no model and prints nothing, so pass each file.
- A mutant is judged within the model's bounds: the domains, constants
  and `state_constraint`. A survivor may be killed by a larger model, and
  a mutant the model cannot tell apart from the original is not always
  equivalent.
- A `Pure` operator is not mutated: it is part of the specification.
- The mutations are few, small and one at a time. All killed is not
  proof that the specification says everything the code does.
- A model whose own check is slow makes every mutant slow: use `--max`,
  or a model with smaller domains.

### `tanny skill`

Print the agent skill for writing and checking specifications: the one of
the Temporal Typing release this Tanny checks, so an agent reads the skill
that matches the tools it runs. With a file `SKILL.md` links to, print that
file:

```sh
tanny skill
tanny skill references/patterns.md
```

## File Discovery and Import Resolution

- **Directory scanning:** When a directory is passed to `tanny check`, `tanny` recursively collects all `*.py` files in lexicographical order, skipping hidden entries (names starting with `.`) and `__pycache__`. It then collects each `.ts`, `.mts`, `.cts` and `.tsx` file that imports from `temporal-typing`, skipping `.d.ts` files and `node_modules`.
- **Which models run:** Only `Model(...)` declarations in the explicitly passed files/directories are checked. Modules loaded transitively through `from ... import ...` supply referenced `@spec` classes, helper functions, type aliases, and `ModelValue` sorts, without executing models defined in those imported files.
- **Imports of a TypeScript file:** TypeScript's compiler finds them, so `--root` is not used.
- **Import search order (Python):**
  - Relative imports (`from .foo import Bar`, `from ..pkg import Baz`) resolve relative to the importing file's directory.
  - Absolute `from pkg.mod import Name` imports search each `--root` directory in order, followed by the importing file's package root (the nearest ancestor directory outside any `__init__.py` package hierarchy). Both `pkg/mod.py` and `pkg/mod/__init__.py` are checked.
- **No execution:** User code is never imported by Python or executed; all declarations are extracted statically from the syntax tree. So code that Python runs when it imports a module, and that may change what the module declares, is `unsupported`, in each file Tanny reads: at the top of a module, a statement other than an import, a definition, a name bound or a docstring (as `Account.withdraw = f`, `patch(Account)` or an `if`, except `if __name__ == "__main__":`); a decorator other than `@property`, `@spec` and `@dataclass` (not `frozen=True`, whose writes raise); and in a class, an `if` or a loop, a `metaclass`, or a special method other than `__init__`, `__post_init__`, `__repr__` and `__str__` (as `__setattr__` or `__eq__`).

## Configuration

Tanny reads the `[tool.tanny]` table of the nearest `pyproject.toml` that
has one, in the current directory or above it, so that CI, pre-commit and
an agent run the same check by `tanny check` alone:

```toml
[tool.tanny]
paths = ["specs"]   # what `tanny check` checks when given no paths
root = ["src"]      # --root, of check, translate, mutate, the MCP tools and tanny lsp
workers = 4         # --workers, of check and the MCP check tool
strict = true       # --strict, of check and the MCP check tool
```

```sh
tanny check                   # tanny check --root src --workers 4 specs
tanny check specs/counter.py  # the path given, with root and workers
tanny check --workers 1       # the command line overrides the table
```

Each key is the default of the flag of its name, and `--help` shows it as
the default of a flag that takes a value; a flag given replaces it, so `--root lib` searches `lib`, not
`src` and `lib`. Paths are relative to the `pyproject.toml`'s directory,
so a check from a subdirectory checks the same files. A key Tanny does not
know, or a value of the wrong type, is an error: each command exits `2`
and names it. The other flags have no key, and `strict`, a flag with no value, cannot be
turned off on the command line once the table turns it on. The GitHub Action
passes paths (`.`) and `--workers` (`1`) of its own, which override the
table's; set its `paths` and `workers` inputs to match.

## Verdicts

`tanny check` emits one verdict per checked model: `PASS`, `FAIL` or
`ERROR`, or, with `--simulate`, `INCONCLUSIVE` where no behavior met a
violation (see [Simulation](#simulation)):

```text
PASS examples/bank_account.py::small_account_model  884 states; deposit.amount ∈ 1..3, withdraw.amount ∈ 1..3; bounded by state_constraint
FAIL examples/die_hard.py::impl_model  invariant not_solved at examples/die_hard.py:55
    1. init: small=0, big=0
    2. fill_big() at examples/die_hard.py:65: small=0, big=5
    3. pour_big_to_small() at examples/die_hard.py:79: small=3, big=2
    4. empty_small() at examples/die_hard.py:68: small=0, big=2
    5. pour_big_to_small() at examples/die_hard.py:79: small=2, big=0
    6. fill_big() at examples/die_hard.py:65: small=2, big=5
    7. pour_big_to_small() at examples/die_hard.py:79: small=3, big=4
```

### `PASS`

Every obligation in the model held across all reachable states. The detail line summarizes:

- Distinct states explored (e.g., `884 states`).
- Quantified action parameter domains (contiguous integer ranges of length > 2 are formatted as `lo..hi`, e.g., `deposit.amount ∈ 1..3`; other domains are formatted as sets).
- `bounded by state_constraint` if the model declares a `state_constraint`.
- `symmetry of <constants>` if symmetry reduction was applied.
- `by contract: <functions>` for each function `Model(..., by_contract=[f])` names, and `trusted: <functions>` for each function an action calls whose contract is trusted (an `Opaque()` one, a contract `Opaque(f)` gives `f`, or one whose body Tanny cannot translate): see [Calls by contract](#calls-by-contract).
- `never taken: <actions>` for each action no reachable state enables, as Kani's vacuity check finds an assertion no run reaches: the `PASS` says nothing of them, which is often a `Requires` too strong. The verdict warns `never-taken`.
- `never run: <file>:<line>, <line>, ...` for each line of a Python action's body that no reachable state runs: the `PASS` says nothing of it either, which is often a domain too small to reach a branch. The verdict warns `never-run`, and `checked.unreached` lists the lines.
- `never triggered: <property> at <file>:<line>` for each `leads_to(p, q)` of a property that is not under a quantifier, whose `p` holds in no reachable state: `p ~> q` holds when `p` never does, so the `PASS` says nothing of it, which is often a `p` that names a state the model cannot reach. The verdict warns `never-triggered`. A `p` with a temporal operator is not looked at.

A line *runs* when the check evaluates a statement on it while it computes
the successors of a reachable state: the action's `Requires` held there,
and the body ran as far as the statement. A statement before a `raise` runs
even though the raise then disables the step; a branch, a loop's body or a
statement after a `return` that no such state gets to does not. Each
statement of the model's own actions is marked, a compound one (`if`,
`for`, `while`) on its first line, each statement of its branches and body
on its own; a line runs if any statement on it does. Lines of an action
that is never taken are not listed: `never taken` names the action. The
bodies of `Pure` methods and functions an action calls, and of the
specifications it refines, are not marked, and neither is a model of a
Temporal IR document or TypeScript file, whose statements have no line of
their own. Like the states, it is a fact of the model's bounds: a line the
domains or a `state_constraint` keep from running may run with larger ones.
The check finds these warnings in the same run as the verdict. A `p` that no
reachable state satisfies is named, with or without fairness:

```python file=specs/never_triggered.py
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Fairness, Model, Property, Requires, State, leads_to, spec, weak_fairness


@spec(
    fair=Fairness(lambda s: weak_fairness(s.tick())),
    reaches_two=Property(lambda s: leads_to(s.n == 1, s.n == 2)),
    reaches_zero=Property(lambda s: leads_to(s.n == 5, s.n == 0)),
)
@dataclass
class Counter:
    n: State[int] = 0

    def tick(self) -> Annotated[None, Action(), Requires(lambda s: s.n < 2)]:
        self.n += 1


counter_model = Model(Counter, check_deadlock=False)
```

```sh
tanny check specs/never_triggered.py
```

```text
PASS specs/never_triggered.py::counter_model  3 states; never triggered: reaches_zero at specs/never_triggered.py:10 (warns never-triggered)
```

```ts file=specs/never_triggered.ts
import { action, fairness, leadsTo, Model, property, requires, spec, type State, weakFairness } from "temporal-typing";

@spec({
  fair: fairness((s: Counter) => weakFairness(s.tick())),
  reachesTwo: property((s: Counter) => leadsTo(s.n === 1, s.n === 2)),
  reachesZero: property((s: Counter) => leadsTo(s.n === 5, s.n === 0)),
})
export class Counter {
  n: State<number> = 0;

  @requires((s: Counter) => s.n < 2)
  @action()
  tick(): void {
    this.n += 1;
  }
}

export const counterModel = new Model(Counter, { checkDeadlock: false });
```

```sh
tanny check specs/never_triggered.ts
```

```text
PASS specs/never_triggered.ts::counterModel  3 states; never triggered: reachesZero at specs/never_triggered.ts:6 (warns never-triggered)
```

If non-fatal warnings were attached to the model, ` (warns code1, code2)` is appended.

#### Calls by contract

`Model(Spec, by_contract=[f])` checks `f`'s contract first, as a model of
`f` would, over the domains `f.x` and `f.return` the model gives
(`domains={int: ...}` names them all); a contract that does not hold is
that `FAIL`. Then each call to `f` in an action's body is any value of the
return type's domain that the return type's `Where` and `f`'s `Ensures`
allow, a choice the search branches on: the body is not run. A function
whose return type is marked `Opaque()` is taken by its contract the same
way in every model, and its contract is trusted, never checked: its body
is not read at all. A `PASS` names both, in the detail and in
`checked.trusted`:

```text
PASS tests/regress/by_contract.py::by_contract  6 states; step.x ∈ 0..6, step.return ∈ 0..6; by contract: by_contract.step
PASS tests/regress/by_contract.py::trusted  3 states; read.return ∈ 0..3; trusted: by_contract.read
```

A call whose arguments break `f`'s `Requires` or a parameter's `Where` is
`FAIL precondition f` (`called from <action>`), and one that no value of
the domain satisfies is `FAIL contract f`. A call taken by contract in a
loop or a comprehension, and a call to an `Opaque()` function anywhere but
an action's body, are `unsupported`. Each call is a choice of its own, so
two calls `f(x)` in one body may give two values.
`weak_fairness` or `strong_fairness` of an action that makes a call by contract
is `unsupported`: fairness forces a step that changes state, so it would force
a value that the function need never return, and `eventually` would pass wrongly.

Two more calls are taken by a contract, trusted the same way:

- A call from an action's body to a function of another module that has
  `Requires` or `Ensures`, whose body Tanny cannot translate. The verdict
  warns `unread-body`, and the model needs a domain for the result as an
  `Opaque()` one does. Where Tanny can translate the body, it runs it; in
  the action's own module, a body it cannot translate is `unsupported`.
- A call to a function of a module Tanny does not read, as `json.loads`,
  where a function marked `Opaque(json.loads)` gives it a contract, in the
  calling module or a module it imports from. A call to one with no such
  contract is `unsupported`.

```text
PASS imported_contracts.py::unread_trusted  3 states; parse_count.return ∈ 0..3; trusted: library.parse_count (warns unread-body)
PASS imported_contracts.py::stub_trusted  3 states; loads.return ∈ 0..3; trusted: library.loads
```

A function of another module may be called by the name `from m import f`
gives it, or as `m.f` after `import m`.

#### Covers

`Cover(p)` in `@spec` is a state the model must reach. It is decided once
the search is complete with no other failure: a model that reaches no
state, kept by its constraints, satisfying `p` is `FAIL cover <name>`, the
first such `Cover` declared, with no trace. A `Cover` that raises is a
`FAIL runtime`.

### `FAIL`

A specification obligation was violated. The output shows `FAIL <file>::<model>  <kind> <name>[ at <file>:<line>][: <detail>]`, followed by a counterexample trace formatted in the syntax of the file's language, Python or TypeScript:

- Step `1` is always `init: var1=val1, var2=val2, ...`.
- Subsequent steps show the action name and bound argument values, the line of the action's `def` (`deposit(amount=2) at bank.py:21: ...`), and the resulting state variables.
- For temporal property (`liveness`) violations, a lasso loop ends with `back to state <N>`.
- TLA⁺ values are decoded back into the language's representations. Python: `True`/`False`, `None`, `'str'`, tuples/lists, `frozenset(...)`, `{k: v}`, and `Sort('name')` for `ModelValue` instances. TypeScript: `true`/`false`, `undefined`, `"str"`, `[a, b]`, `Set {1, 2}`, `Map {k => v}`, and `123n` for a `bigint`.

The `at` of the verdict is the line of the clause that failed: the
`Invariant`, `ActionInvariant`, `Property`, `Assume` or `Cover`; the
`Ensures`, `Action` predicate or return type's `Where` a body disagreed
with (`conformance`); the abstract specification's clause, or the
`Refines` mapping for its `init` and `step` (`refinement`); the variable
or constant whose type's `Where` failed; the `assert` (`assertion`). Where
no one clause failed, it is the line of what the verdict names: the action
of a `runtime` error or a `frame` conformance, and the function of a
`contract` or `precondition`. A `deadlock`, and a runtime error in an
invariant or a constraint, have none. A model of a Temporal IR document or
a TypeScript file gives the places its front-end wrote; `--json` gives the
same as `at`, of the verdict and of each step.

#### Failure kinds

| Kind | Trigger |
| --- | --- |
| `invariant` | An `Invariant` clause or a variable's `Where(...)` type refinement was violated in a reachable state. |
| `action-invariant` | An `ActionInvariant` clause was violated on a transition. |
| `property` | A temporal `Property` clause was violated (e.g., `always`, `eventually`, `leads_to`). |
| `assumption` | An `Assume` clause evaluated to false for the model's constants. |
| `refinement` | A `Refines[AbstractSpec]` obligation failed; `<name>` identifies which part failed (`init`, `step`, or the abstract clause name) and `<detail>` names the abstract spec (`of <Target>`). |
| `contract` | A function's `Ensures` or return-type `Where` failed for some input in the model's domains satisfying `Requires`; or, for a call by contract, no value of the return type's domain satisfies its postconditions. |
| `precondition` | A call by contract broke the function's `Requires` or a parameter's `Where`. |
| `cover` | A `Cover` clause holds in no reachable state the constraints keep, and nothing else failed. |
| `deadlock` | A reachable state has no enabled action and `check_deadlock=True`. |
| `conformance` | A method body disagreed with its `Action` predicate (`predicate`), `Ensures` postcondition (`ensures`), `Modifies` frame (`frame <var>`), or return-type `Where` (`result`). |
| `assertion` | An `assert` statement inside a method body evaluated to false (`assert at line <N>`). |
| `runtime` | A runtime error occurred while evaluating a method body or expression (e.g., division/modulo by zero, index out of range, `KeyError`, popping an empty list, or in TypeScript an integer past its declared range). |
| `trace` | With `--trace`, the trace is no behavior of the model: see [Trace validation](#trace-validation). |
| `induction` | With `--inductive`, a step from a state of the domains where the invariants hold breaks one: see [Inductive invariants](#inductive-invariants). |

### `ERROR`

The model could not be checked. The output shows `ERROR <file>::<model>  <kind>: <file>:<line>: <message>`.
The kind `timeout` or `memory` means a [limit](#time-and-memory-limits) stopped
the check; its message has no `<file>:<line>`.

Python shares a list, set or dict between the names that hold it, and Tanny
copies values, so code where the difference could show is `unsupported`:
keeping a second reference to one that is later changed in place, and changing
what a loop iterates over. An item is never changed in place: write
`x[k] = x[k] + ys` for `x[k] += ys`. Store a copy, as `list(self.xs)`.

## Diagnostics

Diagnostics are reported either as an `ERROR` verdict's `kind` or in a verdict's `warnings` list. The tables are Python's. For a TypeScript file, Temporal Typing's front-end writes the diagnostics into the IR document, with the same fields and the codes of the checker specification (`unsupported: try is not supported in a body` at the file's line), and Tanny adds `no-front-end`.

### Error codes

| Category | Code | Meaning |
| --- | --- | --- |
| Parsing & modules | `syntax-error` | File could not be read or failed Python parsing, or a Temporal IR document could not be read. |
| | `no-front-end` | A TypeScript file, and no TypeScript front-end to read it: `npm install temporal-typing`. |
| | `duplicate-module` | Two loaded files resolve to the same dotted module name. |
| | `unresolved-import` | A referenced symbol was imported from a module not found under `--root` or the package root. |
| Specifications & clauses | `bad-clause` | Malformed `@spec` clause or `Refines` declaration (e.g., positional clause argument, non-lambda predicate, missing mapping). |
| | `misplaced-clause` | Clause used in the wrong position (e.g., method clause on `@spec`, class clause on a method, `Requires`/`Ensures`/`Modifies` without `Action`, or calling an action outside a valid context). |
| | `bad-binding` | A lambda parameter does not match the state or action/function parameters it binds. |
| | `role-conflict` | A field declares multiple roles or a method is both an action and `Pure`. |
| | `no-init` | A `State` or `Ghost` variable has neither a default value nor an `Init` clause. |
| | `missing-type` | An action or contract parameter has no type annotation. |
| | `no-transition` | An action has neither a method body nor an `Action(...)` predicate. |
| | `missing-mapping` | A `Refines` mapping omits an abstract variable or non-matching abstract constant. |
| Models & domains | `bad-model` | Malformed `Model(...)` argument or target (not a specification or contract). |
| | `bad-domain` | Invalid constant value, `Symmetry` argument, or domain expression. |
| | `unbound-constant` | A `Constant` field without a default is missing from `Model(..., constants={...})`. |
| | `no-actions` | The model selects no actions to check. |
| | `missing-domain` | A quantified parameter has no finite domain in `Model(..., domains={...})` (and is not `bool`, `None`, or a `Literal`). |
| | `vacuous` | A parameter domain is empty, or the specification has zero initial states. |
| Expressions & bodies | `unknown-name` | Unbound variable, unknown state field, or unknown clause/action name referenced in `Model`. |
| | `bad-write` | A method body assigns to a `Constant` field. |
| | `bad-arity` | Wrong number of arguments to an operator, builtin, primitive, or action call. |
| | `level-error` | Temporal or primed expression used in an invalid TLA⁺ level context (e.g., `prime(...)` inside a state-level predicate). |
| | `unsupported` | Valid Python or TypeScript construct outside the subset supported by Tanny. |
| Internal | `internal` | Manyan rejected Tanny's generated TLA⁺ translation. This is always a bug in Tanny; please report it with `tanny translate` output. |

### Warning codes

| Code | Meaning |
| --- | --- |
| `unannotated-mutator` | A method without an `Action` annotation mutates `self` state or calls mutating methods on state variables. |
| `symmetry-dropped` | A `Symmetry` declaration was ignored because symmetry reduction is unsound for the model (for example, when checking temporal properties). |
| `never-taken` | A `PASS` whose model has an action no reachable state enables; the detail names it. |
| `never-run` | A `PASS` whose model has a line of an action's body that no reachable state runs; the detail and `checked.unreached` name it. |
| `never-triggered` | A `PASS` whose model has a `leads_to(p, q)` whose `p` no reachable state satisfies; the detail names the property and its line. |
| `not-checked` | Of a file read as code, a public function that was not called: it uses no state, and its hints give no values. |
| `unread-body` | An action calls a function of another module by its contract, trusted, as Tanny cannot translate its body; `checked.trusted` names it. |

## JSON Output

With `--json`, `tanny check` prints a single JSON object to stdout (formal JSON Schema: [schemas/check.v1.json](schemas/check.v1.json)):

```json
{
  "schema_version": 1,
  "diagnostics": [],
  "unread": [],
  "verdicts": [
    {
      "file": "examples/bank_account.py",
      "model": "small_account_model",
      "verdict": "PASS",
      "kind": null,
      "name": null,
      "detail": "884 states; deposit.amount ∈ 1..3, withdraw.amount ∈ 1..3; bounded by state_constraint",
      "warnings": [],
      "trace": [],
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

### Check Schema (`v1`)

| Field | Type | Description |
| --- | --- | --- |
| `schema_version` | `1` | Schema version integer. Additive fields may be added within v1; breaking changes increment `schema_version`. |
| `diagnostics` | `string[]` | All program-level frontend diagnostics formatted as `<path>:<line>:<col>: <code> <message>`. |
| `unread` | `string[]` | Errors outside every model (for example, a file that failed to parse), formatted as `<path>:<line>:<col>: <code> <message>`. |
| `verdicts` | `object[]` | One entry per checked model. |
| `verdicts[].file` | `string` | Path to the file declaring the model (relative to the current working directory when possible). |
| `verdicts[].model` | `string` | Name of the `Model` variable. |
| `verdicts[].verdict` | `"PASS" \| "FAIL" \| "ERROR"` | Outcome of checking the model. |
| `verdicts[].kind` | `string \| null` | Failure kind (`FAIL`) or diagnostic code (`ERROR`); `null` on `PASS`. |
| `verdicts[].name` | `string \| null` | Violated clause, action, refinement part, or function name on `FAIL`; `null` otherwise. |
| `verdicts[].detail` | `string` | Summary (`PASS`), failure detail (`FAIL`), or diagnostic message (`ERROR`). |
| `verdicts[].at` | `string`, absent if none | Where the `FAIL` is in the source, as `file:line`, as the text output's `at` gives it (see [`FAIL`](#fail)). |
| `verdicts[].warnings` | `string[]` | Deduplicated warning codes associated with the model. |
| `verdicts[].trace` | `string[]` | Counterexample steps in the file's syntax, Python or TypeScript (`FAIL` only; empty otherwise). |
| `verdicts[].temporal_trace` | `0`, absent if no `steps` | The version of the trace `steps` is (temporal-typing docs/ir.md §10-11): a `FAIL` with `steps` is a trace a front-end reads back. |
| `verdicts[].steps` | `object[]`, absent if empty | The counterexample as Temporal IR values (temporal-typing docs/ir.md §2), of a Python model as of an IR one: each step's `action` (`null` for the initial state), its `args`, the `state` after it, and, absent for the initial state, `at`, the `file:line` of the action. A Python `tuple[T, ...]` and `list[T]` are each a `seq`, a `set` and `frozenset` a `set`, a `dict` a `map`, a `ModelValue` a `model`, and `None` `null`: the replay reads which one from the class's annotations. A front-end reads it back to replay the trace as a test. Absent when a value of the trace is not an IR value. |
| `verdicts[].checked` | `object`, `PASS` only | What the `PASS` checked: `states`, the `domains` by `action.parameter` (and `function.parameter`, `function.return` for a call by contract) with each value as the source language prints it, whether a state constraint `bounded` the search, the `symmetry` sets applied, the `trusted` functions, `Opaque()` ones, whose contracts it took unchecked (absent if none), and, absent if none, the lines of action bodies no reachable state runs, `unreached`, sorted, as `file:line`; whether it checks deadlock, `check_deadlock`; its `clauses`, each clause it checks, action it takes and contract its calls are taken by: a `kind`, the action or function it is `of`, its `name`, and a `digest` that its layout and comments do not change, of it and the names of what it reads (see [`tanny diff`](#tanny-diff)); `digests`, the version of the digests; and its `constants`, each constant's value by name, absent if none. `tanny diff` compares it. |

### Translate Schema (`v1`)

`tanny translate --json` emits a JSON object conforming to [schemas/translate.v1.json](schemas/translate.v1.json):

| Field | Type | Description |
| --- | --- | --- |
| `schema_version` | `1` | Schema version integer. |
| `prelude` | `string` | The built-in `Py.tla` prelude module. |
| `models` | `object[]` | One entry per selected model (`model`, `error`, and on success `modules` and `cfg`). |
| `unread` | `string[]` | Errors outside every model. |

## Exit Codes

Each command exits `0` when it finds nothing, `1` when it finds something
(a `FAIL`, a mutant that survives, a check weakened), and `2` when it
cannot do what it was asked (an `ERROR`, a file it cannot read, arguments
that are wrong). In CI, fail on anything but `0`; tell `1` from `2` to
know whether the specification or the run is at fault.

| Command | `0` | `1` | `2` |
| --- | --- | --- | --- |
| `tanny check` | every model passes, is inconclusive with `--simulate`, or none is selected | a model fails, and none is an error | a model is an error, a file cannot be read, or `--itf` cannot write |
| `tanny translate` | every model selected is translated | — | a model is refused or not found, or a file cannot be read |
| `tanny diff` | nothing is checked less | something is checked less | a report cannot be read |
| `tanny mutate` | no mutant survives | a mutant survives | a model does not pass or is not found, or a file cannot be read |
| `tanny mcp` | its input ends | — | it cannot write a response |
| `tanny skill` | the file is printed | — | the skill has no such file |
| `tanny lsp` | its input ends, or `exit` follows `shutdown` | `exit` comes before `shutdown`, as the protocol asks | it cannot write a message |

Every command also exits `2` when its arguments, or its
[`[tool.tanny]`](#configuration), are wrong, and `0` for
`--help` and `--version`. Each command's `--help` ends with its row of
this table. A tool's error in `tanny mcp` is a response, not an exit: the
server goes on.

## Stability

Tanny is before 1.0: any command or flag may still change. A stable one
changes only with a line in the CHANGELOG, and its exit codes keep their
meaning. An experimental one may change, or go, in any release, as what
it is for is still being settled.

A command or flag is experimental from the release that adds it until
three releases have shipped after it, unless what it reports changes by
design as Tanny grows, as `tanny mutate`'s survivors do when new mutation
operators are added, or the trace format of `tanny check --trace` does while
its version, `temporal_trace`, is 0. `--help` marks each with `[experimental]`.
These are:

- `tanny check --trace`
- `tanny check --inductive`
- `tanny check --plain`
- `tanny check --inferred`
- `tanny check --replay`
- `tanny check --timeout`
- `tanny check --memory`
- `tanny mutate`
- `tanny lsp`

The MCP server's `trace` of its `check` tool, and its `mutate` tool, are
as experimental as the flag and the command they run.

## CI Integration

### GitHub Actions

Use the composite action published in this repository:

```yaml
name: Verify temporal specs

on: [push, pull_request]

jobs:
  tanny:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: soasme/tanny@v0.17.0
        with:
          root: src/
          paths: specs/
          workers: "4"
```

#### Comment what a pull request checks less

With `diff: true`, on a `pull_request` event, the action also checks the
pull request's base commit, in a temporary git worktree, and the pull
request, each with `--json`, and runs `tanny diff` of the two reports (see
[`tanny diff`](#tanny-diff)). When it names anything, the action posts one
comment on the pull request listing it; on each later push it updates that
comment in place (it carries a hidden `<!-- tanny-diff -->` marker), and
once nothing is named it says so there. With nothing named and no comment
before, it posts none. The step fails on what `diff` names only with
`fail-on-diff: true`; the check's own step passes or fails as it does
without `diff`.

```yaml
name: Verify temporal specs

on: [push, pull_request]

jobs:
  tanny:
    runs-on: ubuntu-latest
    permissions:
      contents: read
      pull-requests: write   # to comment
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0       # the base commit, for its worktree
      - uses: soasme/tanny@v0.17.0
        with:
          root: src/
          paths: specs/
          diff: true
          fail-on-diff: false  # true: fail where the pull request checks less
```

| Input | Default | Description |
| --- | --- | --- |
| `diff` | `false` | On a pull request, check its base too and comment what `tanny diff` names. |
| `fail-on-diff` | `false` | With `diff`, fail the step when `tanny diff` names anything. |
| `github-token` | `${{ github.token }}` | The token the comment is posted with: it needs `pull-requests: write`. |

The pull request side is what `actions/checkout` checked out: on a
`pull_request` event, the merge of the pull request into its base. Without
`fetch-depth: 0` the action fetches the base commit itself. Each side is
checked once more with `--json` (`--json` and `--quiet` dropped from
`args`), so a pull request is checked three times in all: plan the time of
large models. A pull request from a fork gets a read-only token: then the
step warns that it cannot comment, and fails only as `fail-on-diff` says. The shell of each step is
`scripts/action.sh`, which `crates/tanny/tests/action.rs` runs with a `gh`
that records what it is asked.

Or run directly with `uvx`:

```yaml
      - uses: astral-sh/setup-uv@v6
      - run: uvx tanny check --root src/ specs/
```

### Pre-commit

Add Tanny to `.pre-commit-config.yaml`. The hook lives in [tanny-pre-commit](https://github.com/soasme/tanny-pre-commit), which installs Tanny's prebuilt wheel; each tag `vX.Y.Z` runs Tanny `X.Y.Z`:

```yaml
repos:
  - repo: https://github.com/soasme/tanny-pre-commit
    rev: v0.17.0
    hooks:
      - id: tanny
        args: [--root, src/]
```

For larger state spaces, pass `--workers 4` (or the runner's core count) to parallelize state exploration deterministically across worker processes.

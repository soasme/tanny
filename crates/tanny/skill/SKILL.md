---
name: temporal-typing
description: Write, review, and model-check Python and TypeScript behavioural specifications using Temporal Typing annotations and Tanny. Use when specifying state machines, concurrent or distributed protocols, invariants, liveness properties, refinements, or function contracts in Python or TypeScript, or when diagnosing Tanny counterexamples and diagnostics.
---

# Temporal Typing

Write behavioural specifications directly on Python or TypeScript classes and functions, in Python's type annotations (`temporal_typing`) or TypeScript's decorators and types (the `temporal-typing` npm package), then statically model-check them with [Tanny](https://tanny.julin.ai/) (which translates them to TLA⁺ and checks them in process with Manyan without executing user code).

Temporal Typing is before 1.0: names and semantics may change between minor versions. Pin `temporal-typing` and `tanny` in the project, and check the installed version's docs when something here does not match.

## Verification Workflow

Follow this loop whenever writing or editing a specification:

1. **Write the spec and a finite `Model(...)`** (keeping domains small enough for fast exhaustive exploration—typically 2–4 values per parameter or 2–3 processes).
2. **Check statically with Tanny**:
   - Prefer the `tanny` MCP server (`check` and `translate` tools via `tanny mcp`) when connected.
   - Otherwise run:
     ```sh
     uvx tanny check --json <path>
     ```
   - For quick front-end validation without model checking:
     ```sh
     python -m temporal_typing <path>
     ```
   - For TypeScript, with `temporal-typing` installed in the project (`npm install temporal-typing`), the same command checks a `.ts` file or a directory of them; Tanny reads each with the TypeScript front-end:
     ```sh
     uvx tanny check --json <path.ts>
     ```
3. **Inspect the verdict (`PASS`, `FAIL`, `ERROR`)**:
   - `PASS`: Confirm the state count is non-trivial and matches the intended reachable state space. Check `warnings` (`unannotated-mutator`, `symmetry-dropped`, `unused-domain`, and Tanny's `never-taken`: an action no reachable state enables, so nothing it does was checked, and `never-run`: lines of an action's body no reachable state runs, listed in `checked.unreached`). `checked.trusted` lists the `Opaque()` functions whose contracts the PASS took on trust instead of checking.
   - `FAIL`: Read the Python-level counterexample trace step by step. Inspect `kind` and `name` (`invariant`, `action-invariant`, `property`, `assumption`, `refinement`, `contract`, `deadlock`, `conformance`, `assertion`, `runtime`).
   - Before fixing a `FAIL`, replay it on the code: `python -m temporal_typing replay report.json`, or `npx temporal-typing replay report.json` for TypeScript, where `report.json` is `tanny check --json`'s output. `REPRODUCED`: the code has the counterexample; fix the bug it shows. `DIVERGED at step N`: the code does not take the checker's steps; the specification, or the checker's reading of the code, is wrong, and that is what to fix first. `NOT CONFIRMED`: read why (an action with no body, a kind only a checker evaluates, a report with no `steps`). `--pytest FILE` keeps a Python counterexample as a test, `--test FILE` a TypeScript one. A trace `tanny check --itf DIR` writes drives the code as a test: `replay(from_itf(trace, model), path)`, `fromItf` in TypeScript.
   - `ERROR`: Fix the declaration or model error using `kind` and `detail` (`missing-domain`, `level-error`, `no-init`, `unsupported`, etc.). Use `tanny translate <path> <model>` when debugging subtle TLA⁺ translation behaviour.
4. **Show the specification can fail, and that it reaches what it is about**: after the first `PASS` of a new specification, plant one bug (drop a guard, move a bound by one) and confirm Tanny gives `FAIL`, then undo it. A specification no bug can fail checks nothing. `tanny mutate <path>` plants such bugs in every action body and lists each one the specification still passes. Then add a `Cover(lambda s: ...)` to `@spec` for each state the specification is meant to reach, above all one behind a `Requires` or a branch: a model that never gets there passes every invariant about it, and a `Cover` no reachable state satisfies is a `FAIL cover`. For a contract, the domains must hold at least one argument its `Requires` admits.
5. **Test past the model (Python)**: with `temporal-typing[testing]` installed, one line in a test file, `TestX = machine(x_model).TestCase` (`from temporal_typing.testing import machine`), runs the real code on random behaviours and checks every step against the clauses, also where Tanny reports `unsupported`. `machine(x_model, domains={int: st.integers()})` draws past the model's domains. It samples, so a pass is not a proof, and it does not check `Property` or `Fairness`: keep the Tanny check. To check the calls the project's own tests make, wrap them in `with guard(Spec, contract_fn):` or decorate a test with `@guard(module)` (`from temporal_typing.guard import guard`): a call that breaks a clause raises `GuardError` naming the clause, the call and the state before and after it.
6. **Preserve guarantees**: Never silence a `FAIL` by weakening an `Invariant`, `Property`, `Ensures`, or `Refines` clause, or by adding an artificial `state_constraint` that hides reachable bug states. Fix the specification or implementation root cause instead. Weakening is the user's decision, not yours: a clause made weaker or removed, a model deleted, a domain with fewer values, or a new `state_constraint` or `Symmetry`. Ask first, and say it in the commit message: label each change to a specification `initial`, `tightening`, `weakening` or `refactor`, as `Spec-Change: weakening`, and say what was given up. `tanny diff` on the reports before and after names what a change checks less.

## Vocabulary Quick Reference

| Category | Python | TypeScript |
| --- | --- | --- |
| Field & helper roles | `Constant[T]`, `State[T]`, `Ghost[T]`, `Pure[T]`; `Annotated[T, Where(pred)]` | `Constant<T>`, `State<T>`, `Ghost<T>`, `Pure<T>`; `Where<T, typeof pred>` |
| Class clauses (`spec`) | `Assume`, `Init`, `Invariant`, `ActionInvariant`, `Property`, `Fairness`, `Cover` | `assume`, `init`, `invariant`, `actionInvariant`, `property`, `fairness`, `cover` |
| Method clauses | `Action`, `Requires`, `Ensures`, `Modifies` in `Annotated[R, ...]`; or `-> Refines[Abstract]` | `@action`, `@requires`, `@ensures`, `@modifies`; or `@refines(Abstract)` |
| Step & logic primitives | `prime`, `unchanged`, `enabled`, `implies`, `choose` | `prime`, `unchanged`, `enabled`, `implies`, `choose`, `forall`, `exists`, `equal` |
| Temporal & fairness primitives | `always`, `eventually`, `leads_to`, `weak_fairness`, `strong_fairness` | `always`, `eventually`, `leadsTo`, `weakFairness`, `strongFairness` |
| Function contracts | `Requires`, `Ensures` in the return's `Annotated[R, ...]`; `Opaque()` there for a body no checker reads | `contract({ requires, ensures }, fn)`; `opaque: true` in it |
| Models | `Model`, `ModelValue`, `Symmetry`; `Model(S, by_contract=[f])` | `new Model(...)`, `ModelValue<"Sort">`, `symmetry(...)`; `new Model(S, { byContract: [f] })` |

## Authoring Rules & Common Pitfalls

- **Decorator order**: Always place `@spec(...)` **above** `@dataclass` (especially `@dataclass(slots=True)`), otherwise `@spec` sees the wrong class (`misplaced-clause`).
- **State initialization**: Every `State[T]` and `Ghost[T]` field must have either a field default value or an `Init` clause in `@spec(...)` (`no-init`).
- **Before and after state**: Use `s.x` for the pre-state and `prime(s.x)` for the post-state in `Action`, `ActionInvariant`, and `Ensures`. Never use `prime(...)` inside `Assume`, `Init`, or `Invariant` (`level-error`).
- **Three ways to define an action**:
  - Spec only: `Action(lambda s, x: ...)` with a body of `...`; the predicate is the transition.
  - Code as spec: `Action()` with a real body; the body is the transition.
  - Checked implementation: `Action(lambda s, x: ...)` with a real body; Tanny checks the body conforms to the predicate, `Ensures`, `Modifies`, and the return `Where`.
- **Write a predicate from what the action must do, not from its body**: take it from the docs, callers and tests before you read the body. A predicate that copies the body's branches agrees with every bug in them; when the body and what you found disagree, ask the user which is meant.
- **Calls by contract and opaque functions**: `Model(S, by_contract=[f])` checks `f`'s contract once, then takes each call to `f` in an action's body as any result its `Ensures` allow, which keeps the state space small. Mark a function `Opaque()` only when Tanny cannot read its body (parsing, I/O, a library): its contract is then trusted, not checked, and every PASS lists it in `checked.trusted`. A function of another module with a contract whose body Tanny cannot read is trusted the same way where an action calls it (warning `unread-body`); to call a library function such as `json.loads` from an action, give it a contract with `def loads(text: str) -> Annotated[int, Opaque(json.loads), Ensures(...)]: raise NotImplementedError`. Keep a property test or a `guard` on it, which checks the contract on each real call, and call it only from action bodies.
- **Frames (`Modifies`)**: When `Modifies("a", "b")` is declared, all other `State` and `Ghost` variables are implicitly constrained to stay unchanged.
- **Guards (`Requires`)**: A method's `Requires(...)` disables the action when false (it is not a failure). A `raise` in an enabled action's body refuses the call too: the step is not taken. A runtime error Python raises (an index out of range, a missing key, a division by zero) is a `FAIL` (`runtime`), and a failed `assert` a `FAIL` (`assertion`).
- **Pure helpers**: Annotate side-effect-free helper methods and functions with `-> Pure[T]` so clauses and actions can call them. Never mutate `self` in an unannotated method (`unannotated-mutator`).
- **Set comprehensions over sets**: Build `{x for x in some_set ...}` rather than `[x for x in some_set ...]` — a sequence built from an unordered set has no order (`unsupported`).
- **Model domains are keyed by type, not string**: Pass `domains={int: range(1, 4)}` or `domains={Proc: procs}`, never `domains={"amount": ...}` (`bad-domain`).
- **Bounded models & deadlocks**:
  - Use `state_constraint=lambda s: ...` when state variables can grow without bound.
  - Set `check_deadlock=False` on models that intentionally terminate.
- **Liveness requires fairness**: Temporal `Property` clauses (`eventually`, `leads_to`) fail by stuttering unless a `Fairness` clause supplies `weak_fairness(...)` or `strong_fairness(...)`.
- **Symmetry**: Use `Symmetry(procs)` with `ModelValue` subclasses to shrink symmetric state spaces on safety checks; note that symmetry is automatically dropped when checking temporal properties (`symmetry-dropped`).

## TypeScript

The declarations mean the same; the code has JavaScript's meaning:

- **Predicates bind by position**: `(s: Spec, amount: Positive) => ...`; `@ensures` takes the result after the state: `(s, result, amount) => ...`.
- **Compare collections with `equal(a, b)`**: `===` compares arrays, sets and maps by reference. `==` and `null` are refused; use `===` and `undefined`.
- **Integers only**: `number` stops at the safe integers (past them is a failure); write `Math.floor(a / b)` or `Math.trunc(a / b)` for division.
- **No set or map order**: iterating or spreading a `Set` or `Map` is refused; use `forall`, `exists`, `.size`, `.has`.
- **An action with no body** is a property: `@action(pred) name!: (p: P) => void;` in an `abstract class`.
- **Domains are keyed by the type's name as written**: `domains: { Positive: [1, 2, 3], number: range(0, 4) }`.

```ts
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

export const clockModel = new Model(HourClock);
```

## Minimal Python Example

```python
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


clock_model = Model(HourClock)
```

## Reference Patterns

Each language's page has the whole of it: [Python](https://temporal-typing.julin.ai/reference/python/), [TypeScript](https://temporal-typing.julin.ai/reference/typescript/). For complete Python patterns covering `ModelValue` + `Symmetry`, liveness + `Fairness`, `Refines[Abstract]`, and function contracts, see [references/patterns.md](references/patterns.md).

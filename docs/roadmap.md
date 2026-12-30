# Roadmap

Where Tanny is going. These are plans, not features: nothing here is
promised, and the order is not a schedule. Tanny keeps its principles
throughout: it reads source without importing or running it, and it needs
no JVM.

## 1. Plain code, without Temporal Typing

Check ordinary Python and TypeScript with no annotations:

- State is read from module and object variables.
- Actions are read from functions. An early return means the action is not
  allowed in that state.
- Types come from the values and from ordinary type hints.

Temporal Typing stays, as the richer way to write a specification.

## 2. A small property API for plain code

Properties a plain program can state without Temporal Typing:

- `always`, over states and over steps (built)
- `eventually`, `always(eventually(...))`, `eventually(always(...))`,
  `leads_to` (built)
- fairness: `fair` and `strong_fair` (built)
- state constraints, to bound the states explored

## 3. Checker features, for both kinds of code

- Deadlock checking.
- `--explain`, which says which functions cannot be checked and why.
- Shortest counterexample traces, reported in source terms.
- Checking several files in one run.
- Checking a plain `Spec.tla` with its `.cfg` through Manyan.

## 4. Wider language coverage in translation

For Python:

- classes and objects, dataclasses, enums, optionals and typed dicts
- lists, dicts and sets shared between names and changed in place, which are
  refused until a specification says how sharing is modelled, within a step
  and from one step to the next: temporal-typing's reference checker copies
  each variable between steps, so it cannot judge the second
- standard library calls: `str` and `list` methods, `math`
- async functions, where every `await` is a point at which another call
  can run

The same coverage for TypeScript.

## 5. Proofs

Later, proofs through Manyan's Lean prover, with nothing outside Lean.

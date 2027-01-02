# Roadmap

The next priority is automatic model extraction. Tanny should take ordinary
Python or TypeScript, show what it inferred, check it with Manyan and give
the developer a sequence of calls that reproduces a failure. Temporal Typing
is optional. Static analysis reads source without importing or running the
target program and needs no JVM.

## 1. Checking code, without Temporal Typing

Start with the experimental [checking of Python code](plain.md)
([#33](https://github.com/soasme/tanny/issues/33)). It already reads module
state, a subset of classes and public actions. Extend it in this order.

### Infer state, actions and bounds

- Follow branches, returns and calls. Track how values flow through helpers
  and which variables each path reads and writes. Distinguish locals and
  constants from state that survives a call.
- Infer initial values and public entry points. Show each action's guards,
  updates and source locations. Preserve writes before an early return.
- Derive finite input domains from values, types and guards where justified.
  Report any missing domain. Show user bounds separately from inferred
  limits and flag a search that stops early.

Acceptance test: use the [pool example](plain.md) and a TypeScript equivalent
without Temporal Typing. Both must agree on the initial state, enabled calls
and reachable states. An unbounded integer input must prompt a diagnostic
unless its domain can be established or the user supplies a bound.

### Generate, check and replay

Generate a model from the inferred actions and check assertions and runtime
errors with Manyan. Keep source locations through translation. Report the
arguments and changed values at each step. Run the original program only
when the developer explicitly requests replay.

Acceptance test: remove the duplicate reservation guard from the pool and
assert that free and held slots still sum to capacity. Replay two calls to
`take` by the same caller and reproduce the failing assertion on its source
line. Restore the guard and check the same domains again. Compare verdicts,
state counts and shortest trace lengths with independent Python and
TypeScript runs, following the [Python oracle](plain.md#how-it-is-tested).

### Resolve third-party calls

Resolve imports and package versions before applying a library model or an
explicit contract ([#82](https://github.com/soasme/tanny/issues/82)). List
trusted assumptions. Refuse an unknown effect on a checked path with the
call site and missing semantics. Never silently drop it.

First integration: extract a TSX button and its state setter. Tanny maps
the event and captured values to [React.tla](https://github.com/soasme/React.tla),
which supplies queue and commit semantics. Compare one click that calls
`setCount(count + 1)` twice with two functional increments. From zero,
the committed counts must be 1 and 2 respectively in the model and in the
supported React version. An unsupported version must be diagnosed.

## 2. A small property API for code

Keep the [plain property API](plain-properties.md)
([#40](https://github.com/soasme/tanny/issues/40)) available without
Temporal Typing:

- `always`, over states and over steps (built)
- `eventually`, `always(eventually(...))`, `eventually(always(...))`,
  `leads_to` (built)
- fairness: `fair` and `strong_fair` (built)
- state constraints, to bound the states explored

When Temporal Typing annotations are present in a file of code
([#90](https://github.com/soasme/tanny/issues/90)), use them to add invariants,
restrict domains or check inferred writes and postconditions. Keep the
method body as the transition unless the user explicitly trusts a contract.
Test the same pool with and without a redundant invariant. Its reachable
states must match. A declared write set that omits `held` must fail
conformance on a successful reservation.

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

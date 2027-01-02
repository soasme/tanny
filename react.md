# Checking a React button

How `tanny check --plain` reads a TSX component with one state and a button,
and says what one click commits. Tanny maps the click and the values the
handler captured to [React.tla](https://github.com/soasme/React.tla), which
has React's queue and commit rules, and Manyan runs it. The reading is
experimental, and its API can change.

Two components call `setCount` twice in one click. The first sets the count
it rendered with, plus one, twice; the second adds one twice, with updaters:

```tsx file=counter.tsx
import { useState } from "react";

export function Stale() {
  const [count, setCount] = useState(0);
  return (
    <button
      onClick={() => {
        setCount(count + 1);
        setCount(count + 1);
      }}
    >
      {count}
    </button>
  );
}

export function Functional() {
  const [count, setCount] = useState(0);
  function click() {
    setCount((c) => c + 1);
    setCount((c) => c + 1);
  }
  return <button onClick={click}>{count}</button>;
}
```

```sh
mkdir -p node_modules/react && echo '{"version": "19.3.1"}' > node_modules/react/package.json
tanny check --plain --inferred counter.tsx
```

```text
counter.tsx::Stale reads
  react 19.3.1
  state count = 0
  event click at line 7
    update line 8: setCount(count + 1), a value of the render
    update line 9: setCount(count + 1), a value of the render
PASS counter.tsx::Stale  react 19.3.1; 4 states; click commits count = 1
counter.tsx::Functional reads
  react 19.3.1
  state count = 0
  event click at line 19
    update line 20: setCount((c) => c + 1), an update applied to the queue
    update line 21: setCount((c) => c + 1), an update applied to the queue
PASS counter.tsx::Functional  react 19.3.1; 4 states; click commits count = 2
```

```sh
echo '{"version": "18.3.1"}' > node_modules/react/package.json
tanny check --plain counter.tsx
```

```text
PASS counter.tsx::Stale  react 18.3.1; 4 states; click commits count = 1
PASS counter.tsx::Functional  react 18.3.1; 4 states; click commits count = 2
```

```sh
echo '{"version": "17.0.2"}' > node_modules/react/package.json
tanny check --plain counter.tsx
```

```text
ERROR counter.tsx::Stale  unsupported-react: counter.tsx:1: react 17.0.2 is not modelled: React.tla is tested against 18.3.1 and 19.3.1
ERROR counter.tsx::Functional  unsupported-react: counter.tsx:1: react 17.0.2 is not modelled: React.tla is tested against 18.3.1 and 19.3.1
```

From zero, the committed counts are 1 and 2: every `count` in the first
handler is the one of its render, so its second call sets what the first did,
and an updater is applied to what the updates before it made. React 18, the
second run, does the same. Tanny reads the version of React from the
`node_modules/react` above the file, and refuses one React.tla is not tested
against, as the third run shows for React 17.

The examples are TypeScript only: Python has no React.

## The contract

A file that imports from `"react"`, and is a `.tsx` file, is read as
components: each top-level function whose name starts with a capital letter
and that returns JSX. Tanny never runs it.

| | |
|---|---|
| Component | A function with no parameter and a block body: one `const [x, setX] = useState(n)`, any number of handlers, and a last `return` of a `<button>`. `useState` is imported from `"react"`. `n` is a whole number. |
| Button | `<button onClick={h}>` with text and `{x}` as children. `h` is a function written there, or a `function` or `const` arrow of the component. It has no other attribute. |
| Click | The handler's statements, each a call of the setter with one argument. The model is one click: the button has no event after it. |
| Value | A whole number: `0`, `-2`, `x`, and `+` and `-` of them, with parentheses. `x` is the value of the render the handler closed over. The setter's argument is a value. |
| Updater | An argument that is a function of one parameter, `(c) => c + 1`, `c => { return c + 1; }` or `function (c) { return c + 1; }`. Its body is a value of the parameter only. |
| Step | What React.tla does with the calls: the value of a call is `Set`, an updater is `Update`, queued in order and committed after the click. |
| Verdict | `PASS` with the count the click commits, and the two steps: the initial state and the click. `--inferred` shows what was read. |
| React | The installed package's version, in `node_modules/react/package.json`: 18.3.1 or 19.3.1, the releases React.tla is tested against. Any other is `ERROR unsupported-react`; none found is `ERROR unresolved-import`. |

Everything else is refused, with its line, as `ERROR unsupported` that names
what is not read: another hook (`useEffect`, a second `useState`), props, an
attribute or child of the button other than those above, a handler statement
that is not a call of the setter, `*`, a non-integer, an updater that
captures `x`, an `async` handler. Names are scoped as in JavaScript: a parameter of the
handler, a name it declares, or the name of a function expression that hides `x` or
`setX` is not the state or its setter, so a use of it is refused, naming it; as is a
`useState` or a handler the component declares again. A verdict is never a guess: a component
Tanny does not read has no `PASS`.

There is no property to state yet. The verdict says what the click commits,
where Tanny's reading and React.tla's model of React agree with the real
React, as below.

## How it is tested

`tests/react_reference.mjs` renders each component of `tests/react/`, then
random ones, with real React 18.3.1 and 19.3.1 in jsdom, clicks the button,
and waits until React is done. The count it shows must be the count Tanny
commits, in each version. `make oracle` runs it, and `crates/tanny/tests/react.rs`
states what is refused.

What a `PASS` trusts beyond [the rest](trust.md): that React.tla's queue and
commit rules are React's (its own tests compare them with these two
releases), and that `crates/tanny/react` are its modules at the pinned
release (a test checks it).

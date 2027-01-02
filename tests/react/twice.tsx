import { useState } from "react";

// one click: setCount(count + 1) twice commits 1, two functional increments commit 2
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

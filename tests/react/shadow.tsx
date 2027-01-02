import { useState } from "react";

// a parameter that hides the state or its setter, and is not used, or is the updater's own
export function UnusedParameter() {
  const [count, setCount] = useState(0);
  return <button onClick={(count) => setCount(3)}>{count}</button>;
}

export function UnusedSetter() {
  const [count, setCount] = useState(1);
  return <button onClick={(setCount) => {}}>{count}</button>;
}

export function UpdaterOfTheName() {
  const [count, setCount] = useState(0);
  return <button onClick={() => setCount((count) => count + 2)}>{count}</button>;
}

export function UpdaterOfTheSetterName() {
  const [count, setCount] = useState(0);
  return <button onClick={() => setCount(function (setCount) { return setCount - 1; })}>{count}</button>;
}

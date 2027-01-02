import { useState } from "react";

// each name below is not the state or its setter, as in JavaScript: React does
// not give the count Tanny would say if it were, and Tanny refuses it

// the parameter is the click event, so setCount(1) throws
export function SetterIsEvent() {
  const [count, setCount] = useState(0);
  return <button onClick={(setCount) => setCount(1)}>{count}</button>;
}

export function StateIsEvent() {
  const [count, setCount] = useState(0);
  return <button onClick={(count) => setCount(count + 1)}>{count}</button>;
}

export function EventIsSet() {
  const [count, setCount] = useState(0);
  return <button onClick={(e) => setCount(e)}>{count}</button>;
}

export function EventInUpdater() {
  const [count, setCount] = useState(0);
  return <button onClick={(count) => setCount((c) => c + count)}>{count}</button>;
}

export function SetterOfADestructuredParameter() {
  const [count, setCount] = useState(0);
  return <button onClick={({ setCount }) => setCount(1)}>{count}</button>;
}

export function SetterIsDeclaredInTheBlock() {
  const [count, setCount] = useState(0);
  return <button onClick={() => { { const setCount = () => {}; setCount(1); } }}>{count}</button>;
}

export function StateIsDeclaredInTheBlock() {
  const [count, setCount] = useState(0);
  return <button onClick={() => { { let count = 5; setCount(count); } }}>{count}</button>;
}

// the handler's own name hides the setter: it calls itself, and React overflows the stack
export function SetterIsTheHandler() {
  const [count, setCount] = useState(0);
  const click = function setCount() { setCount(1); };
  return <button onClick={click}>{count}</button>;
}

// a handler that is not the component's useState or its state
export function UseStateIsDeclaredAgain() {
  const [count, setCount] = useState(0);
  function useState(x: number) { return [x + 10, () => {}]; }
  return <button onClick={() => setCount(1)}>{count}</button>;
}

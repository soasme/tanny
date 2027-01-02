/**
 * An array is state, read by length and includes.
 *
 * Expected:
 *     PASS
 */

let queue: number[] = [];

export function push(k: 0 | 1) {
  if (queue.length >= 2 || queue.includes(k)) return;
  queue.push(k);
}

export function pop() {
  queue.pop();
}

export function reset(now: boolean) {
  if (!now) return;
  queue = [];
}

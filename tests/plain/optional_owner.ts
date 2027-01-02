/**
 * A state that is a number or undefined.
 *
 * Expected:
 *     PASS
 */

let owner: number | undefined = undefined;

export function take(who: 0 | 1) {
  if (owner !== undefined) return;
  owner = who;
}

export function release() {
  owner = undefined;
}

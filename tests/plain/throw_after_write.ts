/**
 * A throw is a failure, and the writes before it stay.
 *
 * Expected:
 *     FAIL
 */

let n = 0;

export function step(k: 0 | 1) {
  n += 1;
  if (n > 1) throw new Error("too far");
}

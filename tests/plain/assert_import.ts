/**
 * assert of node:assert fails as a throw does.
 *
 * Expected:
 *     FAIL
 */

import assert from "node:assert";

let n = 0;

export function up(k: 0 | 1) {
  n += k;
  assert(n <= 2);
}

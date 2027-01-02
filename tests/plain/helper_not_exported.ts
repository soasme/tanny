/**
 * A function that is not exported is a helper, which is not read yet.
 *
 * Expected:
 *     ERROR unsupported
 */

let n = 0;

function twice(k: number) {
  return k + k;
}

export function up(k: 0 | 1) {
  n = twice(k);
}

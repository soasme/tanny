/**
 * A condition that is not a boolean is read by its truth, which is not read.
 *
 * Expected:
 *     ERROR unsupported
 */

let n = 0;

export function up(k: 0 | 1) {
  if (n) return;
  n += k;
}

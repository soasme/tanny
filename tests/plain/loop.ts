/**
 * A loop is not read.
 *
 * Expected:
 *     ERROR unsupported
 */

let n = 0;

export function up(k: 0 | 1) {
  for (let i = 0; i < 2; i++) n += k;
}

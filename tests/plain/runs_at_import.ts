/**
 * A call at the top of the module runs at import.
 *
 * Expected:
 *     ERROR unsupported
 */

let n = 0;
console.log("loaded");

export function up(k: 0 | 1) {
  n += k;
}

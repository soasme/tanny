/**
 * A parameter with no type has none to take values from.
 *
 * Expected:
 *     ERROR missing-type
 */

let n = 0;

export function up(k) {
  n += 1;
}

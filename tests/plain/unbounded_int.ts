/**
 * A number with no guard or literal type has no values to call with.
 *
 * Expected:
 *     ERROR missing-domain
 */

let total = 0;

export function add(n: number) {
  total += n;
}

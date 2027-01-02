/**
 * The user's bound: a literal type of the numbers to call with.
 *
 * Expected:
 *     PASS
 */

let total = 0;

export function add(n: 1 | 2) {
  total = (total + n) % 3;
}

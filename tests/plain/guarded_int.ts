/**
 * The guard that opens the function is the numbers to call with.
 *
 * Expected:
 *     PASS
 */

const AMOUNTS = [1, 2];
let total = 0;

export function add(n: number) {
  if (!AMOUNTS.includes(n)) return;
  total = (total + n) % 3;
}

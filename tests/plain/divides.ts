/**
 * Division is not read: JavaScript's is not an integer's.
 *
 * Expected:
 *     ERROR unsupported
 */

let n = 4;

export function half(now: boolean) {
  if (!now) return;
  n = n / 2;
}

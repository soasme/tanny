/**
 * Assigning one collection of the state to another shares it.
 *
 * Expected:
 *     ERROR unsupported
 */

let xs: number[] = [];
const ys: number[] = [0];

export function share(now: boolean) {
  if (!now) return;
  xs = ys;
  ys.push(1);
}

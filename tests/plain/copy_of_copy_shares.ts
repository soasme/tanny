/**
 * A copy of an array of arrays shares the arrays it holds, which is not read.
 *
 * Expected:
 *     ERROR unsupported
 */

const base = [[1]];
const copy = [...base];

export function push() {
  copy[0].push(2);
}

export function check() {
  if (base[0].length !== 1) throw new Error("base changed");
}

/**
 * A copy of an array of numbers shares nothing with it.
 *
 * Expected:
 *     PASS
 */

const base = [1, 2];
const copy = [...base];

export function push() {
  if (copy.length < 3) copy.push(3);
}

export function check() {
  if (base.length !== 2) throw new Error("base changed");
}

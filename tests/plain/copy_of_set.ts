/**
 * A copy of a Set, and of an array, as a Set: the copy is made at import.
 *
 * Expected:
 *     PASS
 */

const base = new Set<number>([1]);
const copy = new Set(base);
const list = [1, 1, 2];
const unique = new Set(list);

export function add() {
  copy.add(2);
}

export function check() {
  if (base.size !== 1) throw new Error("base changed");
  if (unique.size !== 2) throw new Error("duplicate kept");
}

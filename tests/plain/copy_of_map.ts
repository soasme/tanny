/**
 * A copy of a Map of plain values shares nothing with it.
 *
 * Expected:
 *     PASS
 */

const base = new Map<string, number>([["a", 1]]);
const copy = new Map(base);

export function put() {
  copy.set("a", 2);
}

export function check() {
  if (base.get("a") !== 1) throw new Error("base changed");
}

/**
 * structuredClone copies what a collection holds.
 *
 * Expected:
 *     PASS
 */

const base = new Map<string, number>([["a", 1]]);
const copy = structuredClone(base);

export function put() {
  copy.set("a", 2);
}

export function check() {
  if (base.get("a") !== 1) throw new Error("base changed");
}

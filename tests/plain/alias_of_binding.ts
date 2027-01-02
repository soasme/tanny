/**
 * A name bound to another name's collection shares it, which is not read.
 *
 * Expected:
 *     ERROR unsupported
 */

const base = new Set<string>();
const held = base;

export function add() {
  held.add("a");
}

export function check() {
  if (base.size !== 0) throw new Error("base changed");
}

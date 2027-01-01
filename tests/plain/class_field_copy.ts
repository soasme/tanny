/**
 * A field that is a copy of a module constant shares nothing with it.
 *
 * Expected:
 *     PASS
 */

const DEFAULT = new Set<string>();

export class Box {
  held = new Set(DEFAULT);

  add() {
    this.held.add("a");
  }
}

export function check() {
  if (DEFAULT.size !== 0) throw new Error("default changed");
}

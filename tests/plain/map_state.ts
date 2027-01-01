/**
 * A Map is state, read by get and has.
 *
 * Expected:
 *     PASS
 */

const owner = new Map<number, string | undefined>();

export function claim(slot: 0 | 1, who: "a" | "b") {
  if (owner.has(slot)) return;
  owner.set(slot, who);
}

export function release(slot: 0 | 1) {
  if (owner.get(slot) === undefined) return;
  owner.delete(slot);
}

/**
 * The pool with no literal type: the guard that opens each action is its domain.
 *
 * Expected:
 *     PASS
 */

const USERS = ["a", "b", "c"];
let free = 2;
const held = new Set<string>();

export function take(who: string) {
  if (!USERS.includes(who) || free === 0 || held.has(who)) return;
  held.add(who);
  free -= 1;
}

export function give(who: string) {
  if (!USERS.includes(who) || !held.has(who)) return;
  held.delete(who);
  free += 1;
  if (free > 2) throw new Error("free is over its capacity");
}

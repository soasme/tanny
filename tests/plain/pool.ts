/**
 * Three takers of two things: a guard returns early, so a call is no step.
 *
 * Expected:
 *     PASS
 */

let free = 2;
const held = new Set<string>();

export function take(who: "a" | "b" | "c") {
  if (free === 0 || held.has(who)) return;
  held.add(who);
  free -= 1;
}

export function give(who: "a" | "b" | "c") {
  if (!held.has(who)) return;
  held.delete(who);
  free += 1;
  if (free > 2) throw new Error("free is over its capacity");
}

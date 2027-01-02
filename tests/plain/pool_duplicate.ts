/**
 * Without the duplicate reservation guard, a caller takes twice.
 *
 * Expected:
 *     FAIL
 */

let free = 2;
const held = new Set<string>();

export function take(who: "a" | "b" | "c") {
  if (free === 0) return;
  held.add(who);
  free -= 1;
  if (free + held.size !== 2) throw new Error("free and held slots do not sum to capacity");
}

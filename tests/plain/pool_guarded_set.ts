/**
 * A Set of the users gives the values too.
 *
 * Expected:
 *     PASS
 */

const USERS = new Set(["a", "b", "c"]);
let free = 2;
const held = new Set<string>();

export function take(who: string) {
  if (!USERS.has(who) || free === 0 || held.has(who)) return;
  held.add(who);
  free -= 1;
}

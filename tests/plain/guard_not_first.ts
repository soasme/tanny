/**
 * A guard after another statement gives no domain.
 *
 * Expected:
 *     ERROR missing-domain
 */

const USERS = ["a", "b"];
let count = 0;

export function take(who: string) {
  count += 1;
  if (!USERS.includes(who)) return;
}

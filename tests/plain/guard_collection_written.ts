/**
 * A collection a function writes is state, and gives no domain.
 *
 * Expected:
 *     ERROR missing-domain
 */

const USERS = ["a", "b"];

export function take(who: string) {
  if (!USERS.includes(who)) return;
  USERS.push(who);
}

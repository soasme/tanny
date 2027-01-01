/**
 * A guard that throws is a failure, so it gives no domain.
 *
 * Expected:
 *     ERROR missing-domain
 */

const USERS = ["a", "b"];
let count = 0;

export function take(who: string) {
  if (!USERS.includes(who)) throw new Error("unknown");
  count = count === 0 ? 1 : 0;
}

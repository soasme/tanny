/**
 * A guard that is not an or gives no domain.
 *
 * Expected:
 *     ERROR missing-domain
 */

const USERS = ["a", "b"];
let count = 0;

export function take(who: string, ok: boolean) {
  if (ok && !USERS.includes(who)) return;
  count = count === 0 ? 1 : 0;
}

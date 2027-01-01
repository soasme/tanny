/**
 * A write before an early return stays.
 *
 * Expected:
 *     PASS
 */

let calls = 0;
let open = false;

export function toggle(force: boolean) {
  open = !open;
  if (force) return;
  calls = calls === 1 ? 0 : 1;
}

/**
 * A Set written with a value twice holds it once.
 *
 * Expected:
 *     PASS
 */

const s = new Set<number>([1, 1, 2]);

export function check(now: boolean) {
  if (!now) return;
  if (s.size !== 2) throw new Error("duplicate kept");
}

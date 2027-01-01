/**
 * A Map entry written twice keeps its last value.
 *
 * Expected:
 *     PASS
 */

const m = new Map<string, number>([["a", 1], ["a", 2]]);

export function check(now: boolean) {
  if (!now) return;
  if (m.get("a") !== 2) throw new Error("first entry kept");
}

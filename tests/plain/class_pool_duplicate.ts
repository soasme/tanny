/**
 * Without the duplicate reservation guard, a caller takes twice.
 *
 * Expected:
 *     FAIL
 */

export class Pool {
  free = 2;
  held = new Set<string>();

  take(who: "a" | "b" | "c", n: 0 | 1) {
    if (this.free === 0) return;
    this.held.add(who);
    this.free -= 1 + n;
    if (this.free + this.held.size !== 2) throw new Error("free and held slots do not sum to capacity");
  }
}

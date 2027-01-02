/**
 * A class with field state and public methods.
 *
 * Expected:
 *     PASS
 */

export class Pool {
  free = 2;
  held = new Set<string>();

  take(who: "a" | "b" | "c") {
    if (this.free === 0 || this.held.has(who)) return;
    this.held.add(who);
    this.free -= 1;
  }

  give(who: "a" | "b" | "c") {
    if (!this.held.has(who)) return;
    this.held.delete(who);
    this.free += 1;
  }
}

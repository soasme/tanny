/**
 * A field bound to a module collection shares it, which is not read.
 *
 * Expected:
 *     ERROR unsupported
 */

const DEFAULT = new Set<string>();

export class Box {
  held = DEFAULT;

  add() {
    this.held.add("a");
  }
}

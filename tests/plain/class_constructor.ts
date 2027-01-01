/**
 * A constructor is not read: a field has its value where it is declared.
 *
 * Expected:
 *     ERROR no-init
 */

export class Box {
  n: number;

  constructor() {
    this.n = 0;
  }

  up(k: 0 | 1) {
    this.n += k;
  }
}

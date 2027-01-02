/**
 * A private method is a helper, which is not read yet.
 *
 * Expected:
 *     ERROR unsupported
 */

export class Box {
  n = 0;

  up(k: 0 | 1) {
    this.bump(k);
  }

  private bump(k: number) {
    this.n += k;
  }
}

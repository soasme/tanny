/**
 * A method may not touch module state.
 *
 * Expected:
 *     ERROR unsupported
 */

let total = 0;

export class Box {
  n = 0;

  up(k: 0 | 1) {
    total += k;
  }
}

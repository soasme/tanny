/**
 * An element written in place is not read.
 *
 * Expected:
 *     ERROR unsupported
 */

const xs: number[] = [0];

export function set(k: 0 | 1) {
  xs[0] = k;
}

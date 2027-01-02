/**
 * Remainder of a divisor written out.
 *
 * Expected:
 *     PASS
 */

let hour = 0;

export function tick() {
  hour = (hour + 1) % 3;
}

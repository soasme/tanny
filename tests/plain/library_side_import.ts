/**
 * An import that only runs the module is refused: what it does is unknown.
 *
 * Expected:
 *     ERROR unsupported
 */

import "not-installed";

let n = 0;

export function step() {
  n = n === 0 ? 1 : 0;
}

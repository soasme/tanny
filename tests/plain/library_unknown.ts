/**
 * A module tanny cannot type gives calls of no known result: refused.
 *
 * Expected:
 *     ERROR unsupported
 *
 * Library:
 *     not-installed.roll -> 0, 1, 2
 */

import { roll } from "not-installed";

let last = 0;

export function throwIt() {
  last = roll(6);
}

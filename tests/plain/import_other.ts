/**
 * Plain code imports nothing but assert.
 *
 * Expected:
 *     ERROR unsupported
 */

import { readFileSync } from "node:fs";

let n = 0;

export function up(k: 0 | 1) {
  n += k;
  readFileSync("x");
}

/**
 * A library call in a condition branches the step, each branch a state.
 *
 * Expected:
 *     PASS
 *
 * Library:
 *     fancy.ready -> false, true
 */

/// <reference path="./stubs/fancy.d.ts" />
import * as fancy from "fancy";

let n = 0;

export function step() {
  if (fancy.ready("d")) n = (n + 1) % 4;
  else n = (n + 2) % 4;
}

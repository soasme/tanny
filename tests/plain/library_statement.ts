/**
 * A call made for its effect is refused: what it changes is unknown.
 *
 * Expected:
 *     ERROR unsupported
 *
 * Library:
 *     fancy.touch -> null
 */

/// <reference path="./stubs/fancy.d.ts" />
import { touch } from "fancy";

let n = 0;

export function step() {
  touch("x");
  n = n === 0 ? 1 : 0;
}

/**
 * A call to code tanny does not read is any value of the result's type,
 * that the declaration gives.
 *
 * Expected:
 *     PASS
 *
 * Library:
 *     fancy.roll -> 0, 1, 2
 */

/// <reference path="./stubs/fancy.d.ts" />
import { roll } from "fancy";

let last = 0;

export function throwIt() {
  last = roll(6);
}

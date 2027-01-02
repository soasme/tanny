/**
 * A value the declaration allows that the code cannot take is a failure.
 *
 * Expected:
 *     FAIL
 *
 * Library:
 *     fancy.roll -> 0, 1, 2
 */

/// <reference path="./stubs/fancy.d.ts" />
import { roll } from "fancy";
import assert from "node:assert";

let last = 0;

export function throwIt() {
  last = roll(6);
  assert(last !== 2);
}

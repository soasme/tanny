/**
 * A module with no state has the call's result as its only choice: the value that fails is found.
 *
 * Expected:
 *     FAIL
 *
 * Library:
 *     fancy.ready -> false, true
 */

/// <reference path="./stubs/fancy.d.ts" />
import { ready } from "fancy";
import assert from "node:assert";

export function look() {
  assert(!ready("flag"));
}

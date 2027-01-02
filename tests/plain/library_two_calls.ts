/**
 * Each call is a choice of its own: two calls in one step may differ.
 *
 * Expected:
 *     PASS
 *
 * Library:
 *     fancy.ready -> false, true
 */

/// <reference path="./stubs/fancy.d.ts" />
import { ready } from "fancy";

let differ = false;

export function probe() {
  differ = ready("a") !== ready("b");
}

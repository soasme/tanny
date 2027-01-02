/**
 * A result of number has no values to choose from.
 *
 * Expected:
 *     ERROR missing-domain
 *
 * Library:
 *     fancy.wide -> 0, 1
 */

/// <reference path="./stubs/fancy.d.ts" />
import { wide } from "fancy";

let last = 0;

export function step() {
  last = wide(1);
}

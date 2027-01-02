/**
 * A call given an array may change it: refused.
 *
 * Expected:
 *     ERROR unsupported
 *
 * Library:
 *     fancy.total -> false, true
 */

/// <reference path="./stubs/fancy.d.ts" />
import { total } from "fancy";

const xs: number[] = [];
let full = false;

export function step() {
  full = total(xs);
  xs.push(1);
}

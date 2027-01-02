/**
 * A default import is called too, and a result may be undefined.
 *
 * Expected:
 *     PASS
 *
 * Library:
 *     fancy.default -> "a", "b", null
 */

/// <reference path="./stubs/fancy.d.ts" />
import fallback from "fancy";

let seen = 0;

export function look() {
  const v = fallback("x");
  if (v === undefined) seen = 0;
  else if (v === "a") seen = 1;
  else seen = 2;
}

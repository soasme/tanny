/**
 * Each call is a choice of its own: two calls in one step may differ.
 *
 * Expected:
 *     PASS
 *
 * Library:
 *     fancy.ready -> false, true
 */

import { ready } from "fancy";

declare module "fancy" {
  export function ready(name: string): boolean;
}

let differ = false;

export function probe() {
  differ = ready("a") !== ready("b");
}

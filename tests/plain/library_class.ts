/**
 * A method of a class calls a library function the same way.
 *
 * Expected:
 *     PASS
 *
 * Library:
 *     fancy.ready -> false, true
 */

/// <reference path="./stubs/fancy.d.ts" />
import { ready } from "fancy";

export class Door {
  open = false;

  toggle() {
    this.open = ready("door");
  }
}

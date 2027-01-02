/**
 * A method of a class calls a library function the same way.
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

export class Door {
  open = false;

  toggle() {
    this.open = ready("door");
  }
}

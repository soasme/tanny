/**
 * An array bound to a second name is shared, which is not read.
 *
 * Expected:
 *     ERROR unsupported
 */

const empty: number[] = [];
const log: number[] = empty;

export function push() {
  log.push(1);
}

export function check() {
  if (empty.length !== 0) throw new Error("empty changed");
}

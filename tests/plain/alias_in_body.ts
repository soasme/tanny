/**
 * A local that holds a collection of the state shares it.
 *
 * Expected:
 *     ERROR unsupported
 */

const held = new Set<number>();

export function take(k: 0 | 1) {
  const alias = held;
  alias.add(k);
}

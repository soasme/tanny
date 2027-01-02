/**
 * An empty collection says nothing of what it holds.
 *
 * Expected:
 *     ERROR missing-type
 */

const held = new Set();

export function take(k: 0 | 1) {
  held.add(k);
}

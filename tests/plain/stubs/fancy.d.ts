declare module "fancy" {
  export function roll(sides: number): 0 | 1 | 2;
  export function ready(name: string): boolean;
  export function total(xs: number[]): boolean;
  export function wide(n: number): number;
  export function touch(name: string): void;
  const fallback: (name: string) => "a" | "b" | undefined;
  export default fallback;
}

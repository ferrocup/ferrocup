// Java that nests, for the tests at the limit on nesting.

/** For each construct, a class with this many levels of it. */
export const NESTED: Readonly<Record<string, (levels: number) => string>> = {
  parentheses: (n) => `class A { int a = ${"(".repeat(n)}b + 1${")".repeat(n)}; }`,
  lambdas: (n) => `class A { Object a = ${"b -> ".repeat(n)}c; }`,
  "lambdas with blocks": (n) =>
    `class A { Object a = ${"b -> { return ".repeat(n)}c${"; }".repeat(n)}; }`,
  calls: (n) => `class A { Object a = ${"f(".repeat(n)}b${")".repeat(n)}; }`,
  blocks: (n) => `class A { void m() { ${"{ x(); ".repeat(n)}${"}".repeat(n)} } }`,
  classes: (n) => `${"class A { ".repeat(n)}${"}".repeat(n)}`,
  negations: (n) => `class A { boolean a = ${"!".repeat(n)}b; }`,
  "if statements": (n) => `class A { void m() { ${"if (a) { ".repeat(n)}x();${"}".repeat(n)} } }`,
};

/** The most levels that `isFollowed`, which holds for one level and not for this many. */
export function deepest(isFollowed: (levels: number) => boolean, tooMany = 1_001): number {
  let [yes, no] = [1, tooMany];
  while (no - yes > 1) {
    const middle = Math.floor((yes + no) / 2);
    if (isFollowed(middle)) {
      yes = middle;
    } else {
      no = middle;
    }
  }
  return yes;
}

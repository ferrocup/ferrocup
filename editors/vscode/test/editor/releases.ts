// The releases that the server of the real-editor test has, besides the one of the version that the
// extension has itself. It has none of any other version.

export const RELEASED = {
  /** A whole release, whose `ferr` is the one that is tested. */
  other: "1.0.1",
  /** Its signature is that of another version. */
  swapped: "1.0.2",
} as const;

module a {
  uses b.C;

  // @formatter:off
  requires z;
  // @formatter:on
  requires y;

  // The reference formatter does not indent this.
}

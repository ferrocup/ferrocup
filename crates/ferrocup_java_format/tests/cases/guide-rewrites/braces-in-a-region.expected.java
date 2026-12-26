class A {
  void a() {
    // @formatter:off
    if (a) b();
    // @formatter:on
    if (a) {
      b();
    }
    if (a) // @formatter:off
      b(); // @formatter:on
    if (a) b(); // @formatter:off
    if (a) b();
    /* @formatter:on */
    while (a)
      if (b) {
        // @formatter:off
        c();
        // @formatter:on
      }
    while (a)
      if (b) {
        c();
      } else {
        // @formatter:off
        c();
        // @formatter:on
      }
  }
}

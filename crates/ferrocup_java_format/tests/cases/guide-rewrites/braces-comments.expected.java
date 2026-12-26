class A {
  void a() {
    if (a) { // b
      c(); // d
    }
    // e
    if (a) {
      /* b */
      c(); /* d */
    }
    e();
    if (a) {
      // b
      c();
    } else { // d
      e();
    }
    if (a) {
      b();
    }
    // c
    else {
      // d
      e();
    }
    // f

    while (a) {
      b(); // c
    }

    // d
    do { // a
      b(); // c
    } while (d);
    do {
      /* a */
      b(); /* c */
    } while (d);
    if (a) {
      if (b) {
        c(); // d
      }
    }
    if (a /* b */) {
      c /* d */(); /* e
      f */
    }
    for (; ; ) { // a
      // b
    }
    while (a) {
      /* b */
    }
    while (a) { // b
    }
    if (a) {
      b();
    }
    /** c */
    int d;
    if (a) {
      b(); // c
    }
  }
}

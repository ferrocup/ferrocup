class EmptyLineAfterACommentAlone {
  void b() { // a
  }

  EmptyLineAfterACommentAlone() { // a
  }

  static { // a
  }

  class C { // a
  }

  interface D { // a
  }

  enum E { // a
  }

  @interface F { // a
  }

  void g() {
    if (h) { // a
    }
    while (h) { // a
    }
    for (; ; ) { // a
    }
    try { // a

    } finally {
    }
    synchronized (h) { // a
    }
    i =
        () -> { // a
        };
    switch (h) { // a
    }
    { // a
    }
    if (h) { // a

    } else { // a

    }
  }

  void b() {
    /* a */
  }

  EmptyLineAfterACommentAlone() {
    /* a */
  }

  static {
    /* a */
  }

  class C {
    /* a */
  }

  interface D {
    /* a */
  }

  @interface F {
    /* a */
  }

  void g() {
    if (h) {
      /* a */
    }
    while (h) {
      /* a */
    }
    for (; ; ) {
      /* a */
    }
    try {
      /* a */

    } finally {
    }
    synchronized (h) {
      /* a */
    }
    i =
        () -> {
          /* a */
        };
    switch (h) {
        /* a */
    }
    {
      /* a */
    }
    if (h) {
      /* a */

    } else {
      /* a */

    }
  }

  void m() {
    /* a */
    /* b */
  }

  void n() {
    /* a */
    /* b */

  }

  void o() {
    /* a */
    // b
  }

  void p() { // a

    // b
  }

  void q() throws R {
    try (S s = t) { // a
    }
    do { // a
    } while (h);
    do {
      /* a */
    } while (h);
    if (h) { // a

    } else if (i) { // a

    }
    try {
      m();
    } catch (R r) { // a

    }
    try {
      m();
    } catch (R r) {
      /* a */

    } finally {
      /* a */

    }
  }

  int[] u = { // a
  };

  int[] v = {
    /* a */
  };

  void w() {
    if (h) {
      m();
    } else {
      /** a */
    }
    if (h) {
      m();
    } else {
      /* a */
      /** b */
    }
    if (h) {
      m();
    } else {
      /// a

    }
    if (h) {
      m();
    } else { // a

    }
    if (h) {
      m();
    } else {
      /* a */

    }
    try {
      m();
    } finally {
      /** a */
    }
    do {
      /** a */
    } while (h);
  }

  void j() { // a
    // b

  }

  void k() {
    // a

  }

  void l() { // a

    m();
  }
}

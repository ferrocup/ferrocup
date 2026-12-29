class EmptyLineAfterDocumentation {
  void a() {
    do {
      /** a */
    } while (h);
    do {
      /** a */
    } while (h);
    do {
      m();
      /** a */
    } while (h);
    do {
      m();
      /** a */
    } while (h);
  }

  void b() {
    if (h) {
      /** a */
    } else if (i) {
      m();

      /**
       * a
       *
       * <p>b
       */
    } else {
      /** a */
    }
    if (h) {
      /** a */
    } else if (i) {
      /* a */
      /** b */
    } else {
      /** a */
    }
  }

  void c() {
    try {
      /** a */
    } catch (R r) {
      /* a */
      /** b */
    } finally {
      /** a */
    }
    try {
      /** a */
    } catch (R r) {
      /** a */
    } finally {
      /** a */
    }
    try {
      m();
      /** a */
    } catch (R r) {
      m();
      /** a */
    } finally {
      m();
      /** a */
    }
  }

  void d() {
    /** a */
  }

  void e() {
    if (h) {
      /** a */

      /** b */
    } else {
      /** a */
      m();
    }
  }

  void f() {
    if (h) {
      /** a */
      /* b */

    } else if (i) {
      /** a */
      // b

    } else if (j) {
      /// a

    } else if (k) {
      /*** a */

    } else {
      m();
    }
  }
}

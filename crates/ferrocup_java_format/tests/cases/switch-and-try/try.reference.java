class Try {
  void clauses() {
    try {
      a();
    } catch (E e) {
      b();
    } finally {
      c();
    }
    try {
    } finally {
    }
    try {
    } catch (E e) {
    } catch (final F f) {
    }
    try {

      a();

    } catch (E | F e) {

      b();

    } finally {

      c();
    }
    try (a) {

      b();
    }
    try {
    } catch (E e) {

      b();
    }
  }

  void parameters() {
    try {
    } catch (@A final E e) {
    }
    try {
    } catch (
        @A(1)
        E e) {
    }
    try {
    } catch (
        @A(1)
        @B
        final E e) {
    }
    try {
    } catch (@A(1) E | F e) {
    }
    try {
    } catch (final @A(1) E e) {
    }
    try {
    } catch (Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        | Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb e) {
    }
    try {
    } catch (final Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        | Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
        | Cccccccc e) {
    }
    try {
    } catch (@A(1)
        Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        | Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
        | Cccccccc e) {
    }
    try {
    } catch (@A
        Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        | Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
        | Cccccccc e) {
    }
    try {
    } catch (Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa e) {
    }
    try {
    } catch (
        Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
            eeeeeeee) {
    }
    try {
    } catch (E
        | Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
            eeeeeeee) {
    }
    try {
    } catch (
        @Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb eeeeeeeeeeee) {
    }
    try {
    } catch (
        @A
        final @B Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
            eeeeeeee) {
    }
  }

  void resources() {
    try (a) {}
    try (A a = b) {
      c();
    }
    try (A a = b; ) {}
    try (A a = b;
        c) {}
    try (@A(1)
            A a = b; /* c */
        // d
        @A(1)
            C c = d) {}
    try (@Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        Bbbbbbbbbbbbbbbbbbbbbbbbbbb cccccccccccccccc = d) {}
    try (@A @B
            Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb ccccccccccccccccccccccccc =
                dddddddddddddddddddddd();
        e) {}
    try (final A a = b;
        C c = d; ) {
    } finally {
    }
    try (@A A a = b) {}
    try (@A(1)
        A a = b) {}
    try (@A(1)
            final A a = b;
        @A(1)
            @B
            C c = d) {}
    try (Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbb =
        cccccccccccccccccccccccccccccccc()) {}
    try (Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbb =
            cccccccccccccccccccccccccccccc();
        Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbb =
            cccccccccccccccccccccccccccccccc()) {}
  }
}

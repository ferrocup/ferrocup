class Comments {
  void groups() {
    switch (a) { // b
      // c

      // d
      case 1: // e
      case 2:
      // f
      case 3:
        g(); /* h */
      case 4:
        i();

      // j

      // k

      case 5:
        // l
    }
    switch (a) {
        // b
    }
    switch (a) {
      default:
        b(); // c
        // d

        // e
    }
  }

  void rules() {
    switch (a) {
      case 1 -> b(); // c
      // d
      case 1, 2 -> b();
      /* d */ case 2 -> // e
          f();
      case /* g */ 3 /* h */ -> /* i */ j();
      case 4
          // k
          ->
          l();
      case 5, // b
          2 ->
          c();
      case 6 ->

          // b
          c();
      case 7 -> { // e
      }
      case 8 -> // e
      {
        f();
      }
      case 9 -> {
        throw b;
      } // d
        // e
    }
  }

  void tries() {
    try {
      a();
    }
    // b
    catch (E /* c */ e) {
    } finally // d
    {
    }
    try {
      a();
    } // b
    catch (/* c */ E | F e) {
    } /* d */ finally {
    }
    try {
    } catch (
        // c
        E e) {
    }
    try {
    } catch (
        // c
        E | F e) {
    }
    try {
    } catch (E // c
        | F e) {
    }
    try {
    } catch (
        @A // c
        E e) {
    }
    try (@A // c
        B b = c) {}
    try (a; // b
        c // d
        ) {}
    try (
    // e
    a) {}
    try (/* e */ a) {}
  }
}

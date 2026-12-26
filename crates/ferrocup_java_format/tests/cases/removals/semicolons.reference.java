package a.b;

class Members {
  int a;
  int b;

  // c
  int c; // d

  void d() {} /* e */

  void e() {}

  Members() {}

  {
  }

  static {
  }

  class F {}
  // g
}

// h
class OnlyComment { // i
}

class Comment {
  /* j */
}

interface G {
  void h();
}

@interface I {
  int j();

  int k() default 1;
}

record L(int m) {
  L {}
}

class Statements {
  void a() {
    int b;
    c(); /* d */ /* e */
    f(); // g
    // h
    i();

    j();
    if (k) {
    } else {
    }
    if (k)
      ;
    else
      ;
    for (; ; )
      ;
  }

  void b() {
    for (int c : d) {}
    while (e) {}
    do
      ;
    while (f);
    g:
    ;
    h:
    {
    }
    try (I i = j; ) {
    } catch (K k) {
    } finally {
    }
    synchronized (l) {
    }
    class M {}
    /** n */
    o();
    /** p */
  }

  int c() {
    switch (d) {
      case 1:
        e();
      case 2:
        f(); // g
        break;
      default:
        {
        }
    }
    switch (d) {
      case 1 -> {}
      default -> {
        e();
      }
    }
    return 1;
  }
}

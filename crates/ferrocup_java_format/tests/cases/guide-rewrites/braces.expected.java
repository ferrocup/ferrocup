class A {
  void a() {
    if (a) {
      b();
    }
    if (a) {
      b();
    } else {
      c();
    }
    if (a) {
      b();
    } else if (c) {
      d();
    } else {
      e();
    }
    if (a) {
      b();
    } else {
      c();
    }
    if (a) {
      b();
    } else {
      c();
    }
    if (a) {
      if (b) {
        c();
      } else {
        d();
      }
    }
    if (a) {
      if (b) {
        c();
      }
    } else {
      d();
    }
    while (a) {
      b();
    }
    do {
      a();
    } while (b);
    for (; ; ) {
      a();
    }
    for (int a = 0, b = 1; a < b; a++, b--) {
      c(a);
    }
    for (A a : b) {
      for (A c : a) {
        d(c);
      }
    }
    a:
    while (b) {
      c:
      do {
        if (d) {
          continue a;
        } else {
          break c;
        }
      } while (e);
    }

    if (a) {
      return;
    }
    if (b) {
      throw c;
    }

    if (a) {
      b();
    }

    while (a) {
      switch (b) {
        case 1:
          if (c) {
            d();
          }
        default:
      }
    }
    if (a) {
      synchronized (b) {
        c();
      }
    }
    if (a) {
      try {
        b();
      } finally {
        c();
      }
    }
    if (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        == bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) {
      cccccccc();
    }
  }

  void empty() {
    if (a) {}
    if (a) {
    } else {
    }
    if (a) {
    } else {
      b();
    }
    while (a) {}
    do {} while (a);
    for (; ; ) {}
    for (A a : b) {}
    while (a) {}
  }

  void written() {
    if (a) {}
    if (a) {
      if (b) {}
    }
    while (a) {
      b();
    }
    b:
    {
      c();
    }
    d:
    e();
    f:
    ;
  }
}

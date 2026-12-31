class A {
  A(
      int b,

      int c) {
    d();
  }

  void a(int b,

         int c) {
    d();
  }

  void b() throws C,

      D {
    d();
  }

  class E
      extends F

      implements G {
    int h;
  }

  record I(int j,

      int k) {
    void l() {}
  }

  void e() {
    for (int f = 0;

        f < 2; f++) {
      d();
    }
    if (a(1,

        2)) {
      d();
    }
    try (E g = h(1,

        2)) {
      d();
    } catch (F |

        G i) {
      d();
    }
    new B(1,

        2) {
      int j;
    };
    d(1,

        2);
    d();
  }
}

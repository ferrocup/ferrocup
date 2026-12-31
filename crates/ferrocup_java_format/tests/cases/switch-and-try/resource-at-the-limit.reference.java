class A {
  void a() {
    try (B b = B.open(C.of(ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc));
        D d = d()) {}
    try (B b =
            B.open(C.of(cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc));
        D d = d()) {}
    try (D d = d();
        B b = B.open(C.of(cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc))) {}
    B bbbbbb = B.open(C.of(cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc));
  }
}

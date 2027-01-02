class A {
  void a() {
    if (not(a.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            x -> {
              y();
            }))
        .c()) {}
  }
}

class B {
  void b() {
    if (not(
        a.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(x -> {
          y();
        }))[1]) {}
    if (not // c
        (a.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(x -> {
          y();
        }))
        .c()) {}
  }
}

class C {
  void c() {
    if (not(a.b(
            x -> {
              y();
            }))
        .c[1]) {}
    if (not(a.b(
            x -> {
              y();
            }))
        .c()[1]) {}
  }
}

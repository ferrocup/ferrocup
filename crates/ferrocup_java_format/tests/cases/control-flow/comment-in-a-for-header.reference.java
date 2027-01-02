class A {
  void a() {
    for (int i = 0;
        ; // x
        ) {}
    for (int i = 0 // x
            ;
        ; ) {}
  }
}

class B {
  void b() {
    for (int i = 0, j = 1 // x
        ;
        i < 2;
        i++) {}
  }
}

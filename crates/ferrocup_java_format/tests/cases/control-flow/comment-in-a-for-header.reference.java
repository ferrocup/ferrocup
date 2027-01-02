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

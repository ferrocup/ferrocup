class A {
  void c(/* none */ ) {}

  void d(/* a */ int b) {}

  void f(
      int b, // c
      int d) {}

  void g(int b // c
      ) {}

  void h( // c
      int d) {}

  void i(
      // c
      int d, int e) {}

  void j(int a /* b */, /* c */ int d) {}

  void l() /* c */ throws /* d */ E /* f */ {}

  void m()
      throws A, // b
          C {}

  void n(/* a */ int b, /* c */ int d) {}

  void o(
      /* a */ int b,
      /* c */
      int d) {}

  void p(
      // none
      ) {}

  void q(int a
      // b
      ) {}

  void r(
      int b, /* c */
      /* d */ int ddddddddddddddddddddddd,
      int eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee,
      int fffffffffffff) {}

  void s(
      /* a */
      /* b */ String nameThatIsLong, /* c */ /* d */
      String anotherNameThatIsLong,
      int cccccccccccc) {}

  void t(int a, int b
      /** c */
      ) {}

  void u()
      // a
      throws E, F {}

  native void v(int a) /*-{
    return 1;
  }-*/;

  void w(
      int a, // b
      int c // d
      ) throws E {}

  void x(
      /* a */

      int b) {}
}

record P(
    // x
    int x,
    // y
    int y // end
    ) implements I {}

@interface B {
  int a() // b
      default 1;
}

class TwoThatStartALine {
  int x = 1
      /* a */
      /* b */
      ;
  int y = /* a */ /* b */ /* c */ 2;

  void f() {
    a(
        b,
        /* a */
        /* b */
        c);
    a(b, /* a */ /* b */ c);
    a(
        b
        /* a */
        /* b */
        /* c */
        );
    a(
        b,
        /* a */
        /* b */
        // c
        d);
  }
}

class CommentBeforeAComma {
  void areShort() {
    foo(
        a, b,
        this // a
            ,
            c);
    foo(
        a // a
            ,
            b,
        c, d);
    foo(
        a, b,
        c
            // a
            ,
            d);
    foo(
        a, b // a
        , c, d);
  }

  void notShort() {
    foo(
        "aaaaaaaaaa", bbbbbbbbbb,
        "cccccccccc" // a
            ,
            dddddddddd);
    new Foo(
        "aaaaaaaaaa", bbbbbbbbbb,
        "cccccccccc" // a
            ,
            dddddddddd);
  }

  void rows() {
    foo(
        "aaaaaaaaaa", bbbbbbbbbb, // a
        "cccccccccc", dddddddddd);
    foo(
        "aaaaaaaaaa", bbbbbbbbbb,
        "cccccccccc", dddddddddd // a
        );
    foo(
        "aaaaaaaaaa", foo(b),
        "cccccccccc",
            foo(
                a // a
                , b));
  }
}

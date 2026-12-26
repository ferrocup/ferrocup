class ArgumentPairs {
  void pairs() {
    foo(
        a, b,
        c, d);
    foo(a, b, c, d);
    foo(a, b, c, d);
    foo("a", b, "c", d);
    foo(
        "a", b,
        "c", d);
    foo(
        "a", bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
        "c", dddddddddddddddddddddddddddddddddddddddddddddddddd);
    foo("a", b, e, "c", d, e);
    foo("a", b, "c", d, "e");
    foo("a", b, "c", d(1));
    foo(
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
        c, d);
    new Foo(
        "a", b,
        "c", d);
    foo(
        "a%s", b,
        "c", d);
    foo(
        "a", b, // c
        "c", d);
    foo(1, b, "c", d);
  }
}

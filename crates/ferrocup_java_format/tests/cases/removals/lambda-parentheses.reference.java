class LambdaParentheses {
  A a = b -> c,
      d = _ -> e,
      f = var -> g,
      h =
          record -> {
            i();
          };
  A a = (B b) -> c, d = (var e) -> f, g = (final var h) -> i, j = () -> k, l = (m, n) -> o;
  A a = (/* b */ c) -> d, e = (f /* g */) -> h, i = /* j */ k -> l, m = n /* o */ -> p;
  A a = b -> c;
  A a = (B) c -> d -> (e);

  void b() {
    a(b -> {
      c();
    });
    a(b ->
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            ccccccccccccccccccccccccccccccccccccccccccccc));
    a.b(c -> d)
        .e(f -> {
          g();
        })
        .h();
    a( // c
        b -> c);
    a(
        b // d
        -> c);
    a(b, /* c */ d -> e);
    a(
        b -> 1234, b -> 1234, b -> 1234, b -> 1234, b -> 1234, b -> 1234, b -> 1234, b -> 1234,
        b -> 1234);
    a(
        b
        // cccccccc
        -> c,
        d);
    return a -> b;
  }
}

class Expressions {
  void expressions() {
    foo(x -> bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(cccccccccccccccccccccccccccccccccccccccc));
    foo(x ->
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccc, dddddddddddddddddddd));
    foo(x ->
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd));
    aaaaaaaaaaaaaaaaaaaa.foo(
        x -> bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(cccccccccccccccccccccccccccccccccccccccc));
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd));
    aaaaaaaaaaaaaaaaaaaa.foo((x, y) ->
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd));
    x =
        aaaaaaaaaaaaaaaaaaaa.foo(x ->
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddd));
    x =
        x ->
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd);
    x = x -> bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(cccccccccccccccccccccccccccccccccccccccc);
    x =
        x ->
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
                .cccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddd)
                .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffffffffffffff);
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
            .cccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddd)
            .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffffffffffffff));
    aaaaaaaaaaaaaaaaaaaa
        .foo(x ->
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccc(dddddddddddddddddddddddddddddd))
        .c();
    aaaaaaaaaaaaaaaaaaaa
        .foo(x ->
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
                .cccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddd)
                .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffffffffffffff))
        .g();
    aaaaaaaaaaaaaaaaaaaa
        .foo(x ->
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccc(dddddddddddddddddddddddddddddd))
        .c()
        .d();
    aaaaaaaaaaaaaaaaaaaa
        .foo(x ->
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
                .cccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddd)
                .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffffffffffffff))
        .g()
        .h();
    aaaaaaaaaaaaaaaaaaaa()
        .foo(x ->
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
                .cccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddd)
                .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffffffffffffff))
        .g()
        .h();
    aaaaaaaaaaaaaaaaaaaa.foo(
        x -> bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb + cccccccccccccccccccccccccccccccccccccccc);
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
            + cccccccccccccccccccccccccccccccccccccccc
            + dddddddddddddddddddddddddddddd);
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        b ? cccccccccccccccccccccccccccccccccccccccc : dddddddddddddddddddddddddddddddddddddddd);
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        y ->
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
                + cccccccccccccccccccccccccccccccccccccccc
                + dddddddddddddddddddddddddddddd);
    aaaaaaaaaaaaaaaaaaaa.foo(x -> y -> bbbbbbbbbbbbbbbbbbbb + cccccccccccccccccccc);
    foo(
        b,
        x ->
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddd));
    foo(b, x -> bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(cccccccccccccccccccc, dddddddddd));
    x =
        foo(
            b,
            x ->
                bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                    cccccccccccccccccccccccccccccccccccccccc,
                    dddddddddddddddddddddddddddddddddddddddd));
    return x ->
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd);
    return foo(x ->
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd));
    return aaaaaaaaaaaaaaaaaaaa.foo(x ->
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd));
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        new Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd));
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        (A)
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddd));
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        (bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
            + dddddddddddddddddddddddddddddddddddddddddddddddddd));
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    aaaaaaaaaaaaaaaaaaaa.foo(
        (A)
            x ->
                bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                    cccccccccccccccccccccccccccccccccccccccc,
                    dddddddddddddddddddddddddddddddddddddddd));
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        switch (x) {
          case 1 -> 2;
          default -> 3;
        });
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        new B() {
          int c;
        });
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        b.d(y -> {
          c();
        }));
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        b.cccccccccccccccccccccccccccccc(dddddddddddddddddddd)
            .d(y -> {
              c();
            }));
    aaaaaaaaaaaaaaaaaaaa.foo(x ->
        b(
            c,
            y -> {
              c();
            }));
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbb(
        x -> c);
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbb(
        x -> c.d());
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        .bbbbbbbbbb(x -> c.dddddddddd());
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbb(
            x -> c.d());
    Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa x = aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbb(x -> {});
    Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbb(x -> cccccccccccccccccccccccccccccc);
  }

  void created() {
    new A(x -> cccccccccccccccccccccccccccccc(dddddddddddddddddddd, eeeeeeeeeeeeeeeeeeee))
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb();
    new A(x -> cccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddd, eeeeeeeeeeeeeeeeeeee))
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb();
    new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(
            x -> cccccccccccccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddd))
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb();
    new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(
            x -> cccccccccccccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddd))
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb()
        .c();
    x =
        new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(
                x -> cccccccccccccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddd))
            .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb()
            .c();
    x =
        new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(
            x -> cccccccccccccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddd));
    new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(
            x -> {
              b();
            })
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb()
        .c();
  }
}

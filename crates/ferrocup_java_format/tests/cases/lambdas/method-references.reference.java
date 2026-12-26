class MethodReferences {
  void references() {
    aaaaaaaaaaaaaaaaaaaa.foo(
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb::cccccccccccccccccccccccccccccccccccccccc);
    aaaaaaaaaaaaaaaaaaaa.foo(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb::cccccccccccccccccccc);
    aaaaaaaaaaaaaaaaaaaa.foo(
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.dddddddddddddddddddddddddddddddddddddddd
            ::cccccccccccccccccccccccccccccccccccccccc);
    aaaaaaaaaaaaaaaaaaaa.foo(
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
                .dddddddddddddddddddddddddddddddddddddddd
                .eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee
            ::cccccccccccccccccccccccccccccccccccccccc);
    aaaaaaaaaaaaaaaaaaaa.foo(bbbbbbbbbb(cccccccccc)::d);
    aaaaaaaaaaaaaaaaaaaa.foo(
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(cccccccccc)
                .dddddddddddddddddddddddddddddddddddddddd(cccccccccccccccccccccccccccccc)
            ::dddddddddddddddddddd);
    aaaaaaaaaaaaaaaaaaaa.foo(
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb().c().dddddddddddddddddddddddddddddddddddddddd()
            ::dddddddddddddddddddd);
    aaaaaaaaaaaaaaaaaaaa.foo(
        Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb<Cccccccccccccccccccccccccccccccccccccccc>
            ::dddddddddddddddddddd);
    aaaaaaaaaaaaaaaaaaaa.foo(
        Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb<
                Cccccccccccccccccccccccccccccccccccccccc, Dddddddddddddddddddddddddddddddddddddddd>
            ::dddddddddddddddddddd);
    aaaaaaaaaaaaaaaaaaaa.foo(Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb[]::new);
    aaaaaaaaaaaaaaaaaaaa.foo(
        b.Cccccccccccccccccccccccccccccccccccccccc<Dddddddddddddddddddddddddddddd>
            ::<Eeeeeeeeeeeeeeeeeeee>new);
    aaaaaaaaaaaaaaaaaaaa.foo(
        b.Cccccccccccccccccccccccccccccccccccccccc
            ::<Eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee,
                Ffffffffffffffffffffffffffffffffffffffff>new);
    aaaaaaaaaaaaaaaaaaaa.foo(
        super
            ::<Eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee,
                Ffffffffffffffffffffffffffffffffffffffff>c);
    aaaaaaaaaaaaaaaaaaaa.foo(this::b);
    aaaaaaaaaaaaaaaaaaaa.foo(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb::cccccccccccccccccccccccccccccc).d();
    aaaaaaaaaaaaaaaaaaaa
        .foo(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb::cccccccccccccccccccccccccccccc)
        .d()
        .e();
    aaaaaaaaaaaaaaaaaaaa.foo(
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
        cccccccccccccccccccccccccccccc::dddddddddddddddddddddddddddddd);
    x =
        (a + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb)
            ::cccccccccccccccccccccccccccccccccccccccccccccccccc;
    x =
        ((A) bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb)
            ::cccccccccccccccccccccccccccccccccccccccccccccccccc;
    x =
        (a
                + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
                + cccccccccccccccccccccccccccccccccccccccccccccccccc)
            ::dddddddddddddddddddddddddddddd;
    x =
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
            ::cccccccccccccccccccccccccccccccccccccccccccccccccc;
    x =
        new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb)
            ::cccccccccccccccccccccccccccccccccccccccccccccccccc;
    x =
        new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb).e()
            ::cccccccccccccccccccccccccccccccccccccccccccccccccc;
    x =
        new A() {
              int b;
            }
            ::c;
    x =
        a[bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb][cccccccccccccccccccccccccccccccccccccccc]
            ::dddddddddddddddddddd;
    x = int[]::clone;
    x =
        b.stream(cccccccccccccccccccccccccccccccccccccccc)
            ::dddddddddddddddddddddddddddddddddddddddd;
    x =
        b.stream(cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd)
            ::dddddddddddddddddddddddddddddddddddddddd;
    x = aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.<C>d()::e;
    x = aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb<C>.D::e;
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb<C>
                    .Dddddddddddddddddddddddddddddddddddddddd<
                Eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee>
            ::e;
  }

  void qualifiers() {
    x =
        a.b(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e;
    x =
        b(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e;
    x =
        a().b(
                    cccccccccccccccccccccccccccccccccccccccccccccccccc,
                    dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e;
    x =
        a().b(
                    cccccccccccccccccccccccccccccccccccccccccccccccccc,
                    dddddddddddddddddddddddddddddddddddddddddddddddddd)
                .c()
            ::e;
    x =
        a.b(
                    cccccccccccccccccccccccccccccccccccccccccccccccccc,
                    dddddddddddddddddddddddddddddddddddddddddddddddddd)
                .c()
            ::e;
    x =
        a.b.d.c(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e;
    x =
        this.c(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e;
    x =
        this.d.c(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e;
    x =
        this.d()
                .c(
                    cccccccccccccccccccccccccccccccccccccccccccccccccc,
                    dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e;
    x =
        a[
                cccccccccccccccccccccccccccccccccccccccccccccccccc
                    + dddddddddddddddddddddddddddddddddddddddddddddddddd]
            ::e;
    x =
        a.b[
                cccccccccccccccccccccccccccccccccccccccccccccccccc
                    + dddddddddddddddddddddddddddddddddddddddddddddddddd]
            ::e;
    x =
        a.b
                .c[
                cccccccccccccccccccccccccccccccccccccccccccccccccc
                    + dddddddddddddddddddddddddddddddddddddddddddddddddd]
            ::e;
    x =
        a().b[
                cccccccccccccccccccccccccccccccccccccccccccccccccc
                    + dddddddddddddddddddddddddddddddddddddddddddddddddd]
            ::e;
    x =
        new A(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e;
    x =
        new A(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd) {}
            ::e;
    x =
        new A(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd) {
              int b;
            }
            ::e;
    x =
        new A(
                    cccccccccccccccccccccccccccccccccccccccccccccccccc,
                    dddddddddddddddddddddddddddddddddddddddddddddddddd)
                .f()
            ::e;
    x =
        new A(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd) {
              int b;
            }.f()
            ::e;
    x =
        new A(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd) {
              int b;
            }.f().g()
            ::e;
    x =
        ((A) b)
                .c(
                    cccccccccccccccccccccccccccccccccccccccccccccccccc,
                    dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e;
    x = ((A) b).c()::e;
    x =
        ((A) bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb)
                .cccccccccccccccccccccccccccccccccccccccccccccccccc()
            ::e;
    x =
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
                    + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb)
                .c()
            ::e;
    x =
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
                + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb)
            ::e;
    x =
        b.stream(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e;
    x =
        b.stream(
                    cccccccccccccccccccccccccccccccccccccccccccccccccc,
                    dddddddddddddddddddddddddddddddddddddddddddddddddd)
                .c()
            ::e;
    x =
        b().stream(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e;
    x =
        A.b(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e;
    x =
        A.b(
                    cccccccccccccccccccccccccccccccccccccccccccccccccc,
                    dddddddddddddddddddddddddddddddddddddddddddddddddd)
                .c()
            ::e;
    x =
        A.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
                .cccccccccccccccccccccccccccccccccccccccccccccccccc
            ::e;
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
                .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
            ::e;
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
                .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
                .c
            ::e;
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
                .Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
            ::e;
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
                .Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
                .Cccccccccccccccccccccccccccccccccccccccccccccccccc
            ::e;
    x =
        b(x -> {
          c();
        })
            ::e;
    x =
        b(
                    x -> {
                      c();
                    })
                .d()
            ::e;
    x =
        a.b(x ->
            cccccccccccccccccccccccccccccccccccccccccccccccccc(
                dddddddddddddddddddddddddddddddddddddddddddddddddd))
            ::e;
    x =
        a
            .new B(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e;
    x =
        a
            .new B(x -> {
              c();
            })
            ::e;
    x =
        new B(x -> {
          c();
        })
            ::e;
    x =
        new B(x ->
            cccccccccccccccccccccccccccccccccccccccccccccccccc(
                dddddddddddddddddddddddddddddddddddddddddddddddddd))
            ::e;
    x =
        foo(
            a.b(
                    cccccccccccccccccccccccccccccccccccccccccccccccccc,
                    dddddddddddddddddddddddddddddddddddddddddddddddddd)
                ::e);
    x =
        foo(
            a::b,
            a.b(
                    cccccccccccccccccccccccccccccccccccccccccccccccccc,
                    dddddddddddddddddddddddddddddddddddddddddddddddddd)
                ::e);
    foo(
        a.b(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd)
            ::e);
    x =
        (a.b(
                cccccccccccccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddddddddddddd))
            ::e;
    x =
        A<
                Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
                Cccccccccccccccccccccccccccccccccccccccccccccccccc>
            ::e;
    x =
        d.A<
                Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
                Cccccccccccccccccccccccccccccccccccccccccccccccccc>
            ::e;
    x =
        a.new B() {
              int c;
            }
            ::e;
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb()
            ::<Cccccccccccccccccccccccccccccc, Dddddddddddddddddddddddddddddd>e;
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb()
            ::<Cccccccccccccccccccccccccccccc, Dddddddddddddddddddddddddddddd,
                Eeeeeeeeeeeeeeeeeeeeeeeeeeeeee>e;
    x =
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb()
            ::<Cccccccccccccccccccccccccccccc, Dddddddddddddddddddddddddddddd,
                Eeeeeeeeeeeeeeeeeeeeeeeeeeeeee>e;
    x =
        a
            ::<Cccccccccccccccccccccccccccccc, Dddddddddddddddddddddddddddddd,
                Eeeeeeeeeeeeeeeeeeeeeeeeeeeeee>e;
    x = a::<Cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc>e;
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
            ::<Cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc>e;
    x =
        (switch (a) {
              default -> b;
            })
            ::c;
    x =
        new int[] {
              1, 2,
            }
            ::c;
    x =
        new int[] {
              aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
              bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
            }
            ::c;
    x =
        new int[cccccccccccccccccccccccccccccccccccccccccccccccccc]
                [dddddddddddddddddddddddddddddddddddddddddddddddddd]
            ::c;
  }
}

class Objects {
  void created() {
    new A(b);
    new A<>();
    new <B>A<C>(d);
    new @A B();
    a.new B();
    new a.b.C(d);
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb().cccccccccccccccccccccccccccccc
    .new Dddddddddddddddddddddddddddddd(eeeeeeeeee, ffffffffff);
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb().cccccccccccccccccccccccccccccc()
    .new Dddddddddddddddddddddddddddddd(eeeeeeeeee, ffffffffff);
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb()
        .cccccccccccccccccccccccccccccc()
        .dddddddddddddddddddddddddddddd()
    .new Dddddddddddddddddddddddddddddd(eeeeeeeeee, ffffffffff);
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb()
    .new Dddddddddddddddddddddddddddddd(eeeeeeeeee, ffffffffff);
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
    .new Dddddddddddddddddddddddddddddd(
        eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffffffffffffff);
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
        .new Dddddddddddddddddddddddddddddd(
            eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffffffffffffff)
        .gggggggggggggggggggg();
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
        .new Dddddddddddddddddddddddddddddd(
            eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffffffffffffff)
        .gggggggggggggggggggg()
        .hhhhhhhhhhhhhhhhhhhh();
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
    .new Dddddddddddddddddddddddddddddd(eeeeeeeeeeeeeeeeeeee)
    .new Dddddddddddddddddddddddddddddd(eeeeeeeeeeeeeeeeeeeeeeeeeeeeee)
    .new Eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffffffffffffff);
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
    .new Dddddddddddddddddddddddddddddddddddddddddddddddddd(eeeeeeeeeeeeeeeeeeee) {
      int a;
    }.f();
    new Aaaaaaaaaaaaaaaaaaaa().new Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb()
        .cccccccccccccccccccccccccccccc()
        .dddddddddddddddddddddddddddddd();
    new Aaaaaaaaaaaaaaaaaaaa(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb).new Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb()
        .cccccccccccccccccccccccccccccc()
        .dddddddddddddddddddddddddddddd();
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb()
            .cccccccccccccccccccccccccccccc
        .new Dddddddddddddddddddddddddddddd(eeeeeeeeee, ffffffffff);
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb()
                .cccccccccccccccccccccccccccccc
            .new Dddddddddddddddddddddddddddddd(eeeeeeeeee, ffffffffff)
            .gggggggggg()
            .hhhhhhhhhh();
    a
    .new <Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, Cccccccccccccccccccccccccccccc,
        Dddddddddddddddddddddddddddddd>Eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffff);
    a
    .new Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb<
        Cccccccccccccccccccccccccccccccccccccccc, Dddddddddddddddddddddddddddddddddddddddd>(
        eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffffffffffffff);
  }

  void bodies() {
    new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) {
      int a;
    }.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
        cccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddd);
    new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) {
      int a;
    }.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(cccccccccccccccccccccccccccccc)
        .dddddddddddddddddddddddddddddd()
        .e();
    new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) {
      int a;
    }.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.dddddddddddddddddddddddddddddd.eeeeeeeeeeeeeeeeeeeeeeeeeeeeee
        .f();
    x =
        new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) {
          int a;
        };
    x =
        new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) {
          int a;
        }.f();
    f(
        new A() {
          int a;
        });
    f(
        new A() {
          int a;
        },
        b);
    f(
        b,
        new A() {
          int a;
        });
    return new A() {
      int a;
    };
    a.b(
        new A() {
          int a;
        });
    a.b(
            new A() {
              int a;
            })
        .c()
        .d();
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            new A() {
              int a;
            })
        .cccccccccccccccccccccccccccccc()
        .d();
    new A(
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
        cccccccccccccccccccccccccccccccccccccccccccccccccc) {
      int a;

      void b() {}
    };
    new A() {};
    a.b(new A() {}, c);
    a.new B(c) {
      int d;
    };
    a.new B(c) {
      int d;
    }.e();
  }
}

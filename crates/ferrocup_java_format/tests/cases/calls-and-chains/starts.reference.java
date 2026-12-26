class Starts {
  void expressions() {
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddd);
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(cccccccccccccccccccccccccccccc)
        .dddddddddddddddddddddddddddddd();
    (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + cccccccccccccccccccccccccccccc)
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddd);
    ((A) aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddd);
    ((A) aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddd)
        .e
        .f(gggggggggg);
    "a"
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccccccccccccc
            .dddddddddddddddddddddddddddddd.eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(yyyyyyyyyy);
    "a"
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccccccccccccc
            .dddddddddddddddddddddddddddddd.eeeeeeeeee(yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy);
    "a"
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccccccccccccc.dddddddddd(
            yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy);
    "a"
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccccccccccccc.dddddddddd(
            yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy, zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz);
    "a"
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.dddddddddd(
            yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy, zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz);
    "a"
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccccccccccccc.<A>dddddddddd(
            yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy, zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz);
    "a"
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccccccccccccc
            .<Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa>dddddddddd(
                yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy, zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz);
    "a"
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
            .<Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa>dddddddddd(
                yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy, zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz);
    "a"
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb()
        .<Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa>dddddddddd(
            yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy, zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz);
    xxx =
        "a"
            .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccccccccccccc
                .dddddddddddddddddddddddddddddd.eeeeeeeeee(yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy)
                .f;
    "a"
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
        .cccccccccccccccccccccccccccccc
        .dddddddddddddddddddddddddddddd
        .eeeeeeeeee(yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy)
        .f();
    "a"
        .<Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa>dddddddddd(
            yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy, zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz);
  }

  void oneArgument() {
    when(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffff);
    when(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffff)
        .gggggggggg();
    whens(
            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffff);
    when(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc,
            dddddddddddddddddddddddddddddddddddddddd,
            eeeeeeeeee))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffff);
    when(
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc,
            dddddddddddddddddddddddddddddddddddddddd,
            eeeeeeeeee));
    x =
        when(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddd,
                eeeeeeeeee,
                ffffffffff))
            .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee;
    x =
        whe(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddd,
                eeeeeeeeee,
                ffffffffff))
            .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee;
    when(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc,
            dddddddddddddddddddddddddddddddddddddddd,
            eeeeeeeeee,
            ffffffffff,
            gggggggggg))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee();
    when(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
            + cccccccccccccccccccccccccccccccccccccccc
            + dddddddddddddddddddddddddddddd)
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee();
    when(
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc
                    + dddddddddddddddddddddddddddddddddddddddd),
            eeeeeeeeee)
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee();
    when(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
            ? cccccccccccccccccccccccccccccccccccccccc
            : dddddddddddddddddddddddddddddddddddddddd)
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee();
    when(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd)
            .eeeeeeeeee(ffffffffff, gggggggggg))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee();
    when(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb[cccccccccccccccccccccccccccccccccccccccc])
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee();
    when((bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb)
            cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc)
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee();
    when(new Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee();
    x =
        when(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd))
            .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffff);
    a.when(
            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffff);
    this.when(
            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffff);
    when(A.b(
            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc,
                dddddddddddddddddddddddddddddddddddddddd,
                eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee,
                ffffffffffffffffffffffffffffff)))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffff);
  }

  void likeTypes() {
    When(
            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffff)
        .gggggggggg();
    A(
            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffff)
        .gggggggggg();
    AB(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffff)
        .gggggggggg();
    when(
            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd))
        .stream()
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffff)
        .gggggggggg();
    when(
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            cccccccccccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddddddd))
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee(ffffffffffffffffffff)
        .gggggggggg()
        .stream();
    Aa()
        .ffffffffffffffffffffffffffffff("s")
        .aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccc)
        .foo();
    aa().ffffffffffffffffffffffffffffff("s")
        .aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccc)
        .foo();
    A[a]
        .dddddddddddddddddddddddddddddd()
        .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee()
        .ffffffffffffffffffffffffffffff()
        .gggggggggggggggggggggggggggggg();
  }
}

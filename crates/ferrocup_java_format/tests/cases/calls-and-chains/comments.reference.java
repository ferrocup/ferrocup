class Comments {
  void a() {
    a() // c
        .b()
        .c();
    a.b() /* c */.c().d();
    a
        // c
        .b()
        .c()
        .d();
    a.b()
        // c
        .c()
        .d();
    a.b()
        /* c */
        .c()
        .d();
    a. // c
        b()
        .c()
        .d();
    a./* c */ b().c();
    a.b( // c
            d)
        .c();
    a.b(
            d, // c
            e)
        .c();
    a.b(
            c // d
            )
        .c();
    a.b(/* c= */ d).c();
    a.b[c] // d
        .e();
    new A( // c
        d);
    new A() // c
    {
      int b;
    };
    a.b() // c
        .new C()
        .d();
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbb() /* c */
        .dddddddddddddddddddd()
        .e();
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbb.dddddddddddddddddddd(
        e, /* f */ ggggggggg);
    ((A) b) // c
        .d().stream();
    ((A) b)
        // c
        .d(e);
    "a" /* b */.c.d(e);
    a.<B, /* c */ D>e();
    a.<B> /* c */e();
    a = b.c() // d
    ;
    a = B.c(d) // e
    ;
    a = B.c // d
    ;
    a = this.c // d
    ;
    a = B.C.class // d
    ;
    a = int.class // d
    ;
    a = b.new C() // d
    ;
    int a = B.c // d
        ,
        e = 1;
    B.c // d
    ++;
  }
}

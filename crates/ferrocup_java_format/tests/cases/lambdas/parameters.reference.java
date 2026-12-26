class Parameters {
  void parameters() {
    foo(
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            cccccccccccccccccccccccccccccc) -> {
          d();
        });
    foo(
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            cccccccccccccccccccccccccccccc,
            dddddddddddddddddddddddddddddd) -> {
          d();
        });
    foo(
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            cccccccccccccccccccccccccccccc,
            dddddddddddddddddddddddddddddd) -> d());
    foo(
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            cccccccccccccccccccccccccccccc) -> dddddddddd(eeeeeeeeee));
    foo(
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            cccccccccccccccccccccccccccccc) ->
            dddddddddddddddddddddddddddddddddddddddd(eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee));
    foo(
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            cccccccccccccccccccccccccccccc,
            dddddddddddddddddddddddddddddd) ->
            dddddddddddddddddddddddddddddddddddddddd(eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee));
    foo(
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            cccccccccccccccccccccccccccccc,
            dddddddddddddddddddddddddddddd) ->
            dddddddddddddddddddddddddddddddddddddddd(
                eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee,
                ffffffffffffffffffffffffffffffffffffffff));
    foo((A aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, B bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, C cccccccccc) ->
        dddddddddddddddddddddddddddddddddddddddd(
            eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffffffffffffff));
    foo(
        (A aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            final B bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            @C D cccccccccc,
            E... f) ->
            dddddddddddddddddddddddddddddddddddddddd(
                eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee,
                ffffffffffffffffffffffffffffffffffffffff));
    x =
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            cccccccccccccccccccccccccccccc,
            dddddddddddddddddddddddddddddd) -> {
          d();
        };
    x =
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            cccccccccccccccccccccccccccccc,
            dddddddddddddddddddddddddddddd) -> d();
    x =
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            cccccccccccccccccccccccccccccc) -> d();
    x =
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            cccccccccccccccccccccccccccccc) ->
            dddddddddddddddddddddddddddddddddddddddd(eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee);
    foo(
        z,
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            cccccccccccccccccccccccccccccc,
            dddddddddddddddddddddddddddddd) -> d());
    foo(
        z,
        (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
            cccccccccccccccccccccccccccccc,
            dddddddddddddddddddddddddddddd) -> {
          d();
        });
    foo(
        (@A(
                b = "cccccccccccccccccccccccccccccccccccccccccccccccccc",
                c = "dddddddddddddddddddddddddddddddddddddddddddddddddd")
            E x) -> {
          d();
        });
    foo((@A int x) -> {
      d();
    });
    foo(a::b);
    x = a::b;
    foo(
        (B a,
            @A(
                b = "cccccccccccccccccccccccccccccccccccccccccccccccccc",
                c = "dddddddddddddddddddddddddddddddddddddddddddddddddd")
            E x) -> {
          d();
        });
    foo(
        (@A(
                b = "cccccccccccccccccccccccccccccccccccccccccccccccccc",
                c = "dddddddddddddddddddddddddddddddddddddddddddddddddd")
            E x,
            B a) -> {
          d();
        });
  }

  void annotations() {
    foo(
        (@Named("x")
            String b,
            int c) -> a);
    foo(
        (@Named("x")
            String b) -> a);
    foo(
        (@Named("x")
            String b) -> {
          a();
        });
    foo(
        (int c,
            @Named("x")
            String b) -> {
          a();
        });
    foo(
        (@Named
            @A("x")
            String b) -> {
          a();
        });
    foo(
        (@A("x")
            final String b) -> {
          a();
        });
    foo((final @A("x") String b) -> {
      a();
    });
    foo((@Named String b) -> {
      a();
    });
    x =
        (@Named("x")
            String b) -> a;
    foo(
        (@Named
            final @A("x") String b) -> {
          a();
        });
    foo(
        (@Named
            @A("x")
            final String b,
            int c) -> {
          a();
        });
    foo(
        (@Named
            @A("x")
            final @Nullable String b,
            int c) -> {
          a();
        });
    foo((final @A("x") String b) -> {
      a();
    });
    foo(
        (@A("x")
            var b) -> a());
    foo(
        (@A(x = 1)
            String... b) -> a());
    foo(
        c,
        (@A(x = 1)
            String b) -> a());
    foo(
        (@A(1)
            @Nullable
            String b) -> a());
    foo(
        (@A
            @Nullable("a")
            String b) -> a());
    foo(
        (@Nullable("a")
            String b) -> a());
    foo(
        (@A(1) // c
            String b) -> a());
    foo(
        (@A(1) /* c */
            String b) -> a());
  }
}

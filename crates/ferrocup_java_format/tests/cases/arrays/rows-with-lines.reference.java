class RowsWithLines {
  void arguments() {
    h =
        Map.of(
            "create",
                request -> {
                  create(request);
                },
            "delete",
                request -> {
                  delete(request);
                });
    h =
        Map.of(
            x -> {
                  create(request);
                },
                "create",
            x -> {
                  delete(request);
                },
                "delete");
    h =
        Map.of(
            "create",
                new H() {
                  int a;
                },
            "delete",
                new H() {
                  int a;
                });
    h =
        Map.of(
            new H() {
                  int a;
                },
                "create",
            new H() {
                  int a;
                },
                "delete");
    h =
        Map.of(
            "create",
                foo.bar(x -> {
                  a();
                }),
            "delete",
                foo.bar(x -> {
                  a();
                }));
    h =
        Map.of(
            "create",
                new int[] {
                  1, 2,
                },
            "delete",
                new int[] {
                  1, 2,
                });
    h =
        Map.of(
            "create",
                switch (a) {
                  default -> 1;
                },
            "delete",
                switch (a) {
                  default -> 1;
                });
    h =
        Map.of(
            "create",
                Map.of(
                    "a", b,
                    "c", d),
            "delete",
                Map.of(
                    "a", b,
                    "c", d));
    h =
        Map.of(
            a,
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                ccccccccccccccccccccccccccccccccccccccccccc, ddddddddddddddddddd),
            c,
            d);
  }

  Object[] a = {
    a,
    new int[] {
      1, 2, 3,
    },
    b,
    c,
    a,
    x -> {
      a();
    },
    b,
    c,
    a,
    new A() {
      int a;
    },
    b,
    c,
    a,
    foo.bar(x -> {
      a();
    }),
    b,
    c,
    a,
    {
      1, 2,
    },
    b,
    c,
    a,
    b,
    c,
    d
  };
  Object[] a = {
    a,
        {
          bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
          bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
        },
        c, d,
    a,
        new B[] {
          bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
          bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
        },
        c, d,
    a, b, c, {1}
  };
  Object[] a = {
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
        {bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccc}, {c}, d,
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
        new B[] {bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccc}, {c}, {d},
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
        foo(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccc), {c}, d
  };
}

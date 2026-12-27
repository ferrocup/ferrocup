class Places {
  @A(
      """
      x
        y
      """)
  int s;

  @interface C {
    String a() default
        """
        x
          y
        """;
  }

  String[] array = {
    """
    x
      y
    """,
    "b"
  };

  String[] array2 = {
    "a",
    """
    x
      y
    """
  };

  String call2 =
      """
      x
        y
      """
          .a()
          .b(c);

  String plus =
      """
      x
        y
      """
          + "a";

  String plus2 =
      "a"
          + """
          x
            y
          """
          + "c";

  Object cast =
      (Object)
          """
          x
            y
          """;

  String cond =
      a
          ? """
          x
            y
          """
          : """
          x
            y
          """;

  boolean eq =
      a
          == """
          x
            y
          """;

  Object lambda =
      () ->
          """
          x
            y
          """;

  void m() {
    a(
        """
        x
          y
        """);
    a(
        1,
        """
        x
          y
        """);
    a(
        """
        x
          y
        """,
        1);
    a.b(
            """
            x
              y
            """)
        .c();
    s =
        """
        x
          y
        """;
    s +=
        """
        x
          y
        """;
  }

  void nested() {
    a(
        b(
            """
            x
              y
            """));
    a(
        b(
            1,
            """
            x
              y
            """),
        c);
    new A(
        """
        x
          y
        """) {};
  }

  Object ret3() {
    return a
        + """
        x
          y
        """;
  }

  void m() {
    assert a
        : """
        x
          y
        """;
  }

  void fmt() {
    a(
        """
        x
          y
        """
            .b(1),
        2);
    a.b(1)
        .c(
            """
            x
              y
            """)
        .d();
  }

  void m() {
    a(
        /* c */ """
        x
          y
        """ /* d */,
        1);
    s = /* e */
        """
        x
          y
        """; // f
  }

  void thrown() {
    throw """
    x
      y
    """
        .a();
  }
}

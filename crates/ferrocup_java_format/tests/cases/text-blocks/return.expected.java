class Return {
  Object ret() {
    if (a)
      return
          """
          x
            y
          """;
    return
        """
        x
          y
        """
            .a();
  }

  Object ret2() {
    return
        """
        x
          y
        """
            + a;
  }

  Object retm() {
    return
"""
x
  y
""";
  }

  Object yield() {
    return switch (a) {
      case 1:
        yield
            """
            x
              y
            """;
      case 2 ->
          """
          x
            y
          """;
      default -> {
        yield
            """
            x
              y
            """;
      }
    };
  }
}

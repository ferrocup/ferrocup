class Region {
  // @formatter:off
  String kept =
      """
      a
        b\
      """;
  // @formatter:on
  String moved =
      """
        a
      b\
      """;
  // @formatter:off
  String after =
      b
          ? c
          : /* @formatter:on */ """
          x
            y
          """;
}

class Content {
  String field =
      """
      x
        y
      """;

  String closedeep =
      """
      x
      """;

  String closeless =
      """
          x
      """;

  String endscontent =
      """
      one
      two\
      """;

  String lastbs =
      """
      a\\\
      """;

  String blank =
      """

      x


      y
      """;

  String empty =
      """
      """;

  String tabs =
      """
      x
      	y
      """;

  String trail =
      """
      x
      y\t
      """;

  String cont =
      """
      x \
      y
      """;

  String quotes =
      """
      a \""" b "" c
      """;
}

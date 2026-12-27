class Margin {
  String fieldmargin =
"""
x
  y
""";

  String emptym =
"""
""";

  String marginclose =
"""
    a
""";

  String marginends =
"""
a
b\
""";

  String callm =
"""
x
  y
"""
          .a();

  String plus3 =
      "a"
          +
"""
x
  y
""";

  void argm() {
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
  }
}

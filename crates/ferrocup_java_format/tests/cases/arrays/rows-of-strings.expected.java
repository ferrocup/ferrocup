class RowsOfStrings {
  Map<String, String> split =
      Map.of(
          "a", "b",
          "c",
              "a long string with some words that go past the end of the line of one hundred"
                  + " columns");

  String[] first = {
    "aaaaaaaaa", "bbbbbbbbbbbb",
    "ccccccccc", "dddddddddddd",
    "a long string with some words that go past the end of the line of one hundred columns, yes it"
            + " does",
        "d"
  };

  Object sums =
      Map.of(
          "a", "b" + "c",
          "d", "e");

  Object otherSums =
      Map.of(
          "a", "b" + c,
          "d", "e" + "f",
          "g", "h" + i);

  Object otherKinds = Map.of("a", b, "c", "d" + "e");
}

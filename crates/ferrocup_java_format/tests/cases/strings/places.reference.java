class Places {
  @Deprecated(
      since =
          "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
              + " sixteen seventeen")
  @SuppressWarnings({
    "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
        + " sixteen",
    "a"
  })
  void m() {
    log(
        "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
            + " sixteen",
        a,
        b);
    log(
        "%s one two three four five six seven eight nine ten eleven twelve thirteen fourteen"
            + " fifteen sixteen",
        a, b);
    throw new IllegalStateException(
        "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
            + " sixteen");
    run(x ->
        "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
            + " sixteen");
    a =
        new String[] {
          "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
              + " sixteen",
          "b"
        };
    a +=
        "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
            + " sixteen";
    n =
        "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen"
            .length();
  }
}

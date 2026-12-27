class Refused {
  void m() {
    a =
        "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
                + " sixteen"
            == b;
    b =
        (Object)
            "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen";
    c =
        a
            * "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen";
    d =
        a
            - "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen";
    e =
        "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
            + " sixteen\1"
            + "2 seventeen";
    f =
        "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
            + " sixteen\\"
            + "u0041 seventeen";
  }
}

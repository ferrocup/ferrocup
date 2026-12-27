@interface Text {
  String value() default "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen";

  String[] others() default {"one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen", "a" + "b"};
}

@Text("one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen")
class Constants {
  static final String WHOLE = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen";
  static final String IN_PIECES = "one two " + "three four five six seven eight nine ten eleven twelve " + "thirteen fourteen fifteen sixteen";
  static final boolean ARE_THE_SAME = WHOLE == "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen";
  static final int WITH_AN_INT = ("" + 1 + "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen" + 2 + 3).length();

  @Text(value = "a" + "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen", others = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen")
  int method(String text) {
    switch (text) {
      case "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen":
        return 1;
      case "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen" + " seventeen" + 'c':
        return 2;
      default:
        return text == "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen" ? 3 : 4;
    }
  }
}

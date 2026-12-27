class Strings {
  String escapes = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen\tseventeen\neighteen\r\n\r\n nineteen\ftwenty \\ \" \' end";
  String octal = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen \1" + "2 \47" + "1 \3" + "77" + "8 \0 seventeen";
  String unicode = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen \u0041\u0020\uu005c\u005c \u005cn \u005c\ seventeen";
  String backslashes = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen \\" + "u0041 \u005c\u005c" + "u0041 seventeen";
  String halves = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen \ud83d" + "\ude00 seventeen \ud83d\ude00";
  String half = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen \ud83d" + "\\u0074 seventeen" + " \ud83d" + "" + "\\u0041 \ud83d" + "\n";
  String halfAndMore = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen \ud83d\\" + "\\u0074 seventeen \ud83d\\\\" + "\u0074 \ud83d\\" + "\\u0041";
  String empty = "" + "" + "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen" + "" + "";
  String spaces = "   one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen      " + "      " + "   ";
  String quotes = \u0022one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen\u0022;

  String chain(int a, char b, Object c) {
    String text = a + b + "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen" + a + b + c + "a" + "b" + "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen" + (a + b) + ("one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen" + c);
    text += "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen";
    text += a - b + "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen" + "seventeen";
    Object cast = (Object) "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen";
    int length = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen".length() + ("a" + "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen").length();
    java.util.function.Supplier<String> lambda = () -> "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen";
    java.util.function.Supplier<Integer> method = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen"::length;
    assert text != null : "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen";
    return a > 1 ? "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen" : String.format("%s one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen", text, cast);
  }
}

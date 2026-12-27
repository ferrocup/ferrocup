package example;

/** Every line of this file ends with a line feed, and its settings ask for a carriage return too. */
record LineFeed(int a ,String b) {
  static final String TEXT = """
    one
    two""";
}

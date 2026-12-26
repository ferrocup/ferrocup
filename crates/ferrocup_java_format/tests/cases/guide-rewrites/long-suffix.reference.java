class LongSuffix {
  long decimal = 1l;
  long underscored = 1_000_000l;
  long hexadecimal = 0xFFl, octal = 017l;
  long binary = 0b1010l;
  long escaped = 1\u006c;
  long uppercase = 2L;
  String text = "1l"; // 1l
  float other = 1.0f;

  // @formatter:off
  long region = 3l;
  // @formatter:on
  long after = 4l;
}

@interface LongSuffixes {
  long value() default 5l;
}

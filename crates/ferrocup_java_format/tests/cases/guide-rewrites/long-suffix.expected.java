class LongSuffix {
  long decimal = 1L;
  long underscored = 1_000_000L;
  long hexadecimal = 0xFFL, octal = 017L;
  long binary = 0b1010L;
  long escaped = 1L;
  long uppercase = 2L;
  String text = "1l"; // 1l
  float other = 1.0f;

  // @formatter:off
  long region = 3l;
  // @formatter:on
  long after = 4L;
}

@interface LongSuffixes {
  long value() default 5L;
}

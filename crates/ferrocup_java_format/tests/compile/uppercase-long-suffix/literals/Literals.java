@interface Value {
  long value() default 1l;
}

@Value(0x2l)
class Literals {
  static final long DECIMAL = 1_000l, HEXADECIMAL = 0xFFl, OCTAL = 017l, BINARY = 0b11l;
  static final long ESCAPED = 1\u006c, ESCAPED_DIGIT = \u0031l;
  static final long LARGEST = 9223372036854775807l, LEAST = 0x8000000000000000l;
  static final String TEXT = "1l";
  long field = 3l;

  @Value(4l)
  void method() {}
}

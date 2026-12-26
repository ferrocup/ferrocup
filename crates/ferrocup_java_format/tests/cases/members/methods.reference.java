abstract class A {
  void a() {}

  void process(String firstArgument, String secondArgument, String thirdArgument, int count) {}

  public static java.util.Map<String, java.util.List<Integer>> longMethodNameThatGoesOn(
      int first, int second) {}

  void readTheThingWithALongNameeeeeeeeeeee(int first, int second, int third) throws IOException {}

  void write(String firstArgumentName, String secondArgumentName, int countttttttttt)
      throws IOException {}

  void copy(
      String firstArgumentName,
      String secondArgumentName,
      String thirdArgumentName,
      String fourthArgumentName)
      throws IOException, AnotherException {}

  void many()
      throws FirstVeryLongExceptionName,
          SecondVeryLongExceptionName,
          ThirdVeryLongExceptionName,
          FourthOne {}

  <T> void generic(T t);

  public <T extends Comparable<T>, U extends java.util.Collection<T>>
      java.util.Map<T, U> genericWithALongName(T t, U u) {}

  public static <T extends Comparable<T>, U extends java.util.Collection<T>>
      java.util.Map<String, java.util.List<Integer>> genericWithALongNameThatGoes(T t, U u, int c)
          throws IOException {}

  int array()[][];

  void receiver(A this, final int... b);

  void inner(A A.this);

  void parameterThatIsLong(
      java.util.Map<String, java.util.Map<String, Integer>> nameeeeeeeeeeeeeeeeeeeeeeeeeeeee) {}

  A(int a) throws B {}

  <T> A(T t) {}

  protected A(
      java.util.Map<String, Integer> firstArgument, java.util.Map<String, Integer> second) {}

  native int b() throws C;
}

record B(int a, int b) {
  B {}
}

record C(String firstArgument, String secondArgument, String thirdArgument, int count, int e) {}

record C(
    String firstArgument,
    String secondArgument,
    String thirdArgument,
    int count,
    int fgeeeeeeeeeeeeeeeeee)
    implements D {}

@interface H {
  int a() default 1;

  String loooooooooooooooooooooong() default "a string that does not fit on the line, not at all";
}

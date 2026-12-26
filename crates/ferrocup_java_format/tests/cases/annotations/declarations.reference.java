@A
@B(1)
public final class C {
  @A
  @Override
  public int d() {}

  @A
  private int e() {}

  @A
  C() {}

  @A
  <T> void f() {}

  @A
  interface D {}

  static @A class E {}

  public @A static @B(1) int g() {}

  @A({1, 2})
  void h() {}
}

@A
@B
enum F {
  @A
  G,
  @A(1)
  H,
  @A
  @B
  I {}
}

@A
record J(int a) {
  @A
  J {}

  @A
  public J(int a, int b) {}
}

@A
@interface K {
  @A
  int a() default 1;
}

@A
non-sealed class L {}

@A
abstract sealed interface M {}

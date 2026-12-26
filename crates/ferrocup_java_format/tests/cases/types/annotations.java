class A {
  java.util.@B List<@C String> d;
  String @B [] e;
  int @B [] @C [] f;
  Map<@B ? extends @C D, @E ?> g;

  void h(@B int @C ... i) {}

  void k(@B A this, int l) {}

  class M {
    M(A A.this) {}
  }
}

class A {
  @A({@B, 1})
  int a;

  @A(
      b = @B,
      c = {@C})
  int b;
}

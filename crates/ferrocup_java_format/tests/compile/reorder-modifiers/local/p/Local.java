package p;

/** The parser takes `static` as the second modifier of a class in a block, and not as the first. */
final public class Local {
  static public int a() {
    final static class A {}
    strictfp static record B(int c) {}
    abstract static interface C {}
    strictfp final class D {}
    return new B(new A().hashCode() + new D().hashCode()).c();
  }
}

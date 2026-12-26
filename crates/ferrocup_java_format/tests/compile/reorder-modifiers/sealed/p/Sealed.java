package p;

/** @deprecated */
sealed abstract public class Sealed {
  /** @deprecated */
  static non-sealed /* a */ public class A extends Sealed {}

  final static private class B extends Sealed {}

  sealed static protected interface C {}

  static final record D(int e) implements C {}

  strictfp static non-sealed abstract class F implements C {}
}

package p;

/** @deprecated */
strictfp abstract public class Declarations {
  final static public int A = 1;
  static /** @deprecated */ public volatile int b;
  /** @deprecated */
  transient private int c;
  volatile static /* c */ protected // d
      int d;

  static @Deprecated public final int E = 2;

  synchronized strictfp final private void f() {}

  /** @deprecated */
  native static public void g(final int h);

  abstract protected int i();

  strictfp static private final class J {}

  /** @deprecated */
  static private interface K {
    strictfp default void l() {}

    static final public int M = 3;

    abstract public void n();
  }

  static protected enum O {
    P
  }

  abstract static public @interface Q {
    abstract public int r() default 1;
  }
}

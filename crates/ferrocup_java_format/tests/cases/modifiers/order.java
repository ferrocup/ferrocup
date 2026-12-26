strictfp abstract public class Order {
  final static public int A = 1;
  volatile transient static protected int b;
  static private final int c = 2;
  public static final int d = 3;
  synchronized static final private strictfp void e() {}
  native synchronized final public void f();
  abstract protected void g();

  void h(final int i) {
    final int j = 1;
    strictfp abstract class K {}
    for (final int l : m) {}
  }

  sealed static public interface N permits O, P {}
  non-sealed static public class O implements N {}
  static non-sealed abstract private class P implements N {}
  final static record Q() {}

  interface R {
    strictfp default void s() {}
    static public final int T = 1;
    abstract public void u();
    static private strictfp void v() {}
  }

  static @interface W {
    abstract public int x() default 1;
  }
}

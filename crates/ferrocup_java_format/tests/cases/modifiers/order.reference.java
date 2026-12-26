public abstract strictfp class Order {
  public static final int A = 1;
  protected static transient volatile int b;
  private static final int c = 2;
  public static final int d = 3;

  private static final synchronized strictfp void e() {}

  public final synchronized native void f();

  protected abstract void g();

  void h(final int i) {
    final int j = 1;
    abstract strictfp class K {}
    for (final int l : m) {}
  }

  public static sealed interface N permits O, P {}

  public static non-sealed class O implements N {}

  private abstract static non-sealed class P implements N {}

  static final record Q() {}

  interface R {
    default strictfp void s() {}

    public static final int T = 1;

    public abstract void u();

    private static strictfp void v() {}
  }

  static @interface W {
    public abstract int x() default 1;
  }
}

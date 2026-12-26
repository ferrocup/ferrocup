import org.jspecify.annotations.Nullable;

final @A public class Annotations {
  @A public static int b;
  static @A public int c;
  static final @A protected private volatile int d;
  public static @A int e;
  public static final @Nullable String f;
  final @Nullable private static String g;

  /** h */
  @A
  static final @B(1) public synchronized void i() {}
}

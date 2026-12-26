import org.jspecify.annotations.Nullable;

final @A public class Annotations {
  @A static public int b;
  static @A public int c;
  final static @A private volatile protected int d;
  static public @A int e;
  final static public @Nullable String f;
  final @Nullable static private String g;

  /** h */
  @A
  final static @B(1) synchronized public void i() {}
}

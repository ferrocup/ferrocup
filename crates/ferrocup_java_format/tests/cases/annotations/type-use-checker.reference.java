package a;

import org.checkerframework.checker.nullness.qual.NonNull;
import org.checkerframework.checker.nullness.qual.Nullable;

class A {
  @Nullable int a() {}

  @B
  @NonNull int c(@Nullable int d, @B @Nullable int e) {}

  @Nullable
  public int f() {}

  public @Nullable int g() {}

  @Nullable
  @B
  int h() {}

  @Nullable
  A() {}

  @Nullable
  class I {}

  @B(1)
  @Nullable int j;

  @B @Nullable int k;

  @Nullable int lllllllllllllllllllllllllllllllllllllllllll =
      "mmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmm";

  @B
  @Nullable int lllllllllllllllllllllllllllllllllllllllllll =
      "mmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmm";
}

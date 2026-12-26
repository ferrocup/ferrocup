package a;

import static org.jspecify.annotations.NonNull.a;

import javax.annotation.Nullable;
import org.jspecify.annotations.*;

class A {
  @Nullable
  int a() {}

  @NonNull
  int b() {}

  @org.jspecify.annotations.Nullable
  int c() {}
}

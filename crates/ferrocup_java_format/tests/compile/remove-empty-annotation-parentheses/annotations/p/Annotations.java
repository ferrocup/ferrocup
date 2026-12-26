package p;

import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.util.List;

@Annotations.A()
@Deprecated()
public class Annotations {
  @Retention(RetentionPolicy.RUNTIME)
  @interface A {
    int a() default 1;
    B b() default @B( );
  }

  @Retention(RetentionPolicy.RUNTIME)
  @Target({ElementType.TYPE_USE, ElementType.TYPE_PARAMETER})
  @interface B {}

  @A() public int c;
  @A(b = @B()) @Deprecated /* d */ () final int d = 1;

  @A() <@B() T extends @B() Object> int @B() [] e(final @A() int f, List<@B() ? super @B() T> g) {
    @SuppressWarnings({}) @A() int h = (@B() int) 1L;
    return new int[h];
  }

  enum I { @A() J, @Deprecated() K() {} }
}

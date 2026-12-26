@A() @B( ) @C.D(
) package a;

import e.F;

@A() @B(1) class G {
  @A() int a;
  @A() @B() public @C() int b;
  @A() @B(1) int c;
  @A({}) int d;
  @A(/* e */) int e;
  @A /* f */ () int f;
  @A() /* g */ int g;
  @A() // h
  int h;
  @A(@B()) int i;
  @A(b = @B(), c = @C()) int j;
  @A() /** k */ int k;

  @A() <@B() T extends @C() F> @D() T l(@A() int m, final @B() int n) throws @C() O {
    @A() int o;
    @A() final int p = 1;
    for (@A() int q : r) {}
    int @A() [] s;
    java.util.@A() List<@B() ? extends @C() F> t;
    try (@A() U u = v) {} catch (@A() W w) {}
    return (@A() T) x;
  }
}

enum Y {
  @A() B,
  @C() D(1) {},
}

record Z(@A() int a, @B() @C() int b) {}

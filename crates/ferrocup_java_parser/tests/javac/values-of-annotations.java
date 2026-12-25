@A(1 + 2) @B(b = c ? d : e) @C(c.d) @D(c()) @E((int) c) @F(int.class) @G(b[].class) @H(-1) @I({"c" + "d", "e"}) @J("c" + "d" + e) @K(b = (c = d)) @L(new B()) @M(a++) class A {}
@interface N { int a() default 1 + 2; int b() default c ? d : e; }

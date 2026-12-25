@interface A {
    int a() default 1;
    int[] b()[] default {1, 2,};
    B c() default @B;
    C[] d() default {@C, @C(1)};
    int E = 1, F = 2;
    String g();
    int h(int i) throws J default 3;
}

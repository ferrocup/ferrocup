class A {
    A() {}
    public A(int a) throws B, c.D {}
    <T> A(T... b) {}
    @E <T> A(T b) {}
    A(char c);
    A(long d) default 1;
    class F { F(A A.this, int g) {} }
}

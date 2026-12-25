class A<B> {
    void a(A<B> this) {}
    void b(@C A<B> this, int c, String... d) {}
    void c(final A<B> this) throws E {}
    class F {
        F(@G A A.this) {}
        void g(H.I a.b.A.this, int c) {}
        void h(int this) {}
        void i(J[] this) {}
    }
}

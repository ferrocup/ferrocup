class A {
    Object a = new @B C() {};
    Object d = new @B @C E<F>(g) {
        int h;
    };
    Object i = new j.@B C<F>(g) {};
    Object k = new @B C();
    Object l = m.new @B C() {};
    Object n = new @B C<D>.@E F() {};
    Object o = new <P> @B C.D() {};
}

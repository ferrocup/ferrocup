class A {
    Object[] a = {
        b instanceof C(D d),
        b instanceof C(),
        b instanceof C(D d, E e),
        b instanceof C(var d, var e),
        b instanceof C(final D d, @E F f),
        b instanceof C(D(E e), F()),
        b instanceof C<D>(E e),
        b instanceof C.D(E e),
        b instanceof C<D>.E(F f),
        b instanceof C(D[] d, int[] e, E<F>[] g),
        b instanceof C(int d),
        b instanceof C(D d) && e,
        b instanceof C(D d) == e,
        b instanceof C(D d) ? e : f,
        b instanceof when(C c),
        b instanceof C(when d, D when),
        b instanceof C(D yield),
    };
}

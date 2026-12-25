class A {
    Object[] a = {
        b instanceof C,
        b instanceof C.D,
        b instanceof C<D>,
        b instanceof C<D>[],
        b instanceof int[],
        b instanceof @E C,
        b instanceof C && c,
        b instanceof C == c,
        b instanceof C ? c : d,
        c + b instanceof D,
        b < c instanceof D > e,
        b instanceof C instanceof D,
        !(b instanceof C),
    };
}

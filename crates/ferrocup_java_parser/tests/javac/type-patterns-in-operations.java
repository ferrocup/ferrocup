class A {
    Object[] a = {
        b instanceof C c && c,
        b instanceof C c || d,
        b instanceof C c ? d : e,
        b instanceof C c == d,
        b instanceof C c + d,
        b instanceof C c < d,
        b instanceof C c & d,
        b instanceof C c instanceof D d,
        b instanceof C c = d,
        b instanceof C && c instanceof D d && e,
        !(b instanceof C c),
        b(c instanceof D d, e),
        b(c instanceof D<E> f, g > h),
        b + c instanceof D d,
        b -> c instanceof D d,
        b ? c instanceof D d : e instanceof F f,
    };
}

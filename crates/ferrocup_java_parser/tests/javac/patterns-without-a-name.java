class A {
    Object[] a = {
        b instanceof C _,
        b instanceof C(_),
        b instanceof C(_, _),
        b instanceof C(D _, var _),
        b instanceof C(D(_), _),
        b instanceof C(final _, @D _),
    };
}

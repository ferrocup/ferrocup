class A {
    Object[] a = {
        b::c::d,
        b::c.d,
        b::c.d(),
        b::c[1],
        b::c++,
        b::new::c,
        B[]::new::c,
        -b::c,
        (B) c::d,
        b::c + d,
        b::c == d::e,
        b::c ? d::e : f::g,
        b = c::d,
        b(c::d, E<F>::g, int[]::new),
    };
}

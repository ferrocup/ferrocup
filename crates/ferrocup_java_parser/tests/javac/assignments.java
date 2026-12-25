class A {
    Object[] a = {
        b = c,
        b = c = d,
        b += c -= d *= e /= f %= g &= h |= i ^= j,
        b <<= c >>= d >>>= e,
        b[1] = c,
        b.c = d,
        b = c ? d : e,
        (b) = c,
        b ? c : d = e,
        1 = b,
        b + c = d,
        -b = c,
        b() = c,
    };
}

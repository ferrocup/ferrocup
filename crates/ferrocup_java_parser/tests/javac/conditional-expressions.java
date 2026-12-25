class A {
    Object[] a = {
        b ? c : d,
        b ? c : d ? e : f,
        b ? c ? d : e : f,
        b ? c = d : e,
        b || c ? d + e : f + g,
        b ? c : (d = e),
    };
}

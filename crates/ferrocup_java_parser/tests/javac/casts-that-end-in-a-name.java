class A {
    Object[] a = {
        (a<b>.c) d,
        (a<b>.c & d) e,
        (a<b> & d) + e,
        (d & a<b>) + e,
        (a[] & b) + c,
        (a & int) + c,
        (int & a[]) + c,
        (a<b>.c<d>) + e,
        (a<b>.c[]) + d,
        (int & a) c,
    };
}

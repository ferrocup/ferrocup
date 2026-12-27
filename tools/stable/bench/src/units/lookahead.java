class Lookahead_N_ {
    boolean less(int a, int b, int c, int d) {
        boolean one = a < b, two = a < b && c > d, three = (a < b) == (c > (d));
        f(a < b, c > d);
        i = a < b ? c : d;
        return a < b || (a) < (b) || a >> 1 < b >>> 2;
    }

    void types() {
        List<String> a;
        Map<String, List<int[]>> b = new HashMap<String, List<int[]>>();
        Outer<A>.Inner<B, ? super C<D>>[] c;
        java.util.Map.Entry<K, V> d = null;
        Object e = List<String>::new, f = Outer.Inner<A>[]::new, g = int[]::clone;
        this.<A, B<C>>call(a).<D>call();
        for (Map.Entry<A, B> h : i.<C>entries()) {}
        label: j = k;
        l[m] = n;
        o[] p;
        q.r[] s;
    }

    void parentheses(Object o) {
        Object a = (b), c = (b) + d, e = (b) - d, f = (int) -g, h = (B) i, j = (B) (i), k = (B) !l;
        Object m = (B<C>) n, p = (B[]) n, q = (B & C<D>) n, r = (B.C) n, s = (byte[][]) n;
        Object t = (B) u -> v, w = (B) (u) -> v, x = (B) () -> v;
        Object y = () -> 1, z = (a1) -> a1, a2 = (b2, c2) -> b2, a3 = (int b3) -> b3;
        Object a4 = (B<C> b4, final D... c4) -> { return b4; }, a5 = (var b5, var c5) -> c5;
        Object a6 = ((((b)))), a7 = ((B) (((b)))), a8 = (b < c), a9 = (b.c(d)).e;
        if ((a) != null && (b)) {}
        call((a), (b) -> c, (D) e, (f), (g) + h);
        switch (o) { case A(B<C> b, D d) -> {} case E e when (e) == (f) -> {} default -> {} }
    }
}


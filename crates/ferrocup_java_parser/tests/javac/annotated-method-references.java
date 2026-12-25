class A {
    Object[] a = {
        @B C::d,
        @B C<D>::e,
        @B C<D>.E::f,
        @B int[]::new,
        @B C[]::new,
        @B C @D []::new,
        @B int @C []::new,
        @B(1) @C D::e,
    };
}

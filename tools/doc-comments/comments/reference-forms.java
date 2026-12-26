interface A {
    /** {@link A.B<C>.D[]#e} {@link A<?>} {@link A<? extends B, ? super C[]>} {@link A<B & C>} {@link A<>} {@link A<B,>} */
    int a1 = 0;

    /** {@link A#b( int , A... c )} {@link A#b(A..., B)} {@link A#b(A c[])} {@link A#b(this)} {@link A#b(,A)} {@link A#b(int a b)} */
    int a2 = 0;

    /** {@link a(b)} {@link A.b()} {@link A<B>()} {@link A#b(c)d} {@link A#b[]} {@link A..b} {@link A#} {@link A#b()#c} */
    int a3 = 0;

    /** {@link A#b(int,
     * int) c} {@link A<
     * B>#c} {@link A (b)} {@link a$b_1#é} */
    int a4 = 0;
}

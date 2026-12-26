interface A {
    /** {@link #a} {@link #a()} {@link #a(int a, int b)} {@link A#b(java.util.List<String>, int[], A...)} */
    int a1 = 0;

    /** {@link A<B>} {@link A<B, C<D>>#e(F)} {@link A<?>} {@link A<? extends B>} {@link A[]} {@link int} */
    int a2 = 0;

    /** {@link A#b(int,
     * int) c} {@link A#b( int )} {@link A#b(int ...)} {@link A#b(int[] []...)} {@link A$b} {@link A #b} */
    int a3 = 0;

    /** {@link A.} {@link .a} {@link A..b} {@link A#} {@link A#1} {@link A#<T>b(T)} {@link A#b(} {@link A#b()c} */
    int a4 = 0;

    /** {@link A#b(int)[]} {@link A#b,c} {@link A<} {@link A<B} {@link A.b(int)} {@link A#b#c} {@link @A} {@link /A} */
    int a5 = 0;

    /** {@link A#b(1)} {@link A#b(int,)} {@link A#b(,)} {@link A-b} {@link A<B>C} {@link A#b(int) c} {@link a.int} */
    int a6 = 0;
}

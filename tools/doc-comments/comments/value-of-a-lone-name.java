interface A {
    /** {@value A.B} {@value A.B.C} {@value A<B>} {@value A[]} {@value int} {@value void} {@value A} */
    int a1 = 0;

    /** {@value var} {@value yield} {@value record} {@value sealed} {@value permits} {@value class} {@value _} */
    int a2 = 0;

    /** {@value m/A} {@value m.n/A} {@value m/} {@value m/A.B} {@value m/int} {@value m/var} */
    int a3 = 0;

    /** {@value A.B#c} {@value A<B>#c} {@value int#c} {@value var#c} {@value c(int)} {@value A.c(int)} */
    int a4 = 0;

    /** {@value "%d" A} {@value "%d" A.B} {@value %d int} {@value %d var} */
    int a5 = 0;

    /** a {@value A.B } b {@value A.B
     * } c {@value A[
     * ]} d */
    int a6 = 0;

    /** {@link A.B} {@link int} {@link var} {@linkplain A[]} */
    int a7 = 0;

    /// {@value A.B} {@value A} {@value int} {@value var} {@value A.B#c} {@link var}
    int a8 = 0;
}

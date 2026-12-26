interface A {
    /** {@code a
     * } @b */
    int a1 = 0;

    /** {@value #a
     * } @b */
    int a2 = 0;

    /** a <!--
     * --> @b */
    int a3 = 0;

    /** <a
     * > @b */
    int a4 = 0;

    /** <a b='
     * '> @c */
    int a5 = 0;

    /** {@link A
     * } @b {@link A b
     * } @c {@code
     * b} @d */
    int a6 = 0;
}

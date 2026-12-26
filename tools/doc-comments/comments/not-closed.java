interface A {
    /** a {@code b
     * c
     */
    int a1 = 0;

    /** a {@foo b {c} */
    int a2 = 0;

    /** a {@link A b */
    int a3 = 0;

    /** a {@link A <b>c</b> &amp; {@code d} */
    int a4 = 0;

    /** a {@link A {@code b} {@foo {@link C d */
    int a5 = 0;

    /** a {@value */
    int a6 = 0;

    /** a {@inheritDoc */
    int a7 = 0;
}

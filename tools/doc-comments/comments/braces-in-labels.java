interface A {
    /** {@link A {} b} {@link A {c} {d} e} {@link A {b @@} c} {@link A *@/ b} */
    int a1 = 0;

    /** {@link A {@@} b} c} d */
    int a2 = 0;

    /** {@link A {@@ b} c */
    int a3 = 0;

    /** {@link A {
     * @@ b} c} d */
    int a4 = 0;

    /** {@link A {@ b} c} {@link A {@1} c} {@link A {@foo {@@ x} c} d */
    int a5 = 0;
}

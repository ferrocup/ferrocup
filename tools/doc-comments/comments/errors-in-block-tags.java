interface A {
    /** @param 1 {@code
     * @since a} b
     * @since c */
    int a1 = 0;

    /** @see 1 {@link A
     * @since b} c
     * @since d */
    int a2 = 0;

    /** @see 1 <!--
     * @since a --> b */
    int a3 = 0;

    /** @see 1 <a b="
     * @since c"> d */
    int a4 = 0;
}

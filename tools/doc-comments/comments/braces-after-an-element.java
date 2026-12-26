interface A {
    /** {@link A {a<b>} c} */
    int a1 = 0;

    /** {@link A {<b>}
     * c} */
    int a2 = 0;

    /** {@link A {<b>}&amp;} */
    int a3 = 0;

    /** {@link A {<b>} {c}} */
    int a4 = 0;

    /** {@link A {{<b>} } c} */
    int a5 = 0;

    /** {@link A {<b>}} */
    int a6 = 0;

    /** {@link A {&amp;} c} */
    int a7 = 0;

    /** {@link A <b> {c}} */
    int a8 = 0;
}

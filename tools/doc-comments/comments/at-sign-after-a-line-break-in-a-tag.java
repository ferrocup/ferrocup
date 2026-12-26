interface A {
    /** {@index a
     * } @b */
    int a1 = 0;

    /** {@index
     * a} @b */
    int a2 = 0;

    /** {@index "a
     * b"} @c */
    int a3 = 0;

    /** {@index
     * "a"} @b */
    int a4 = 0;

    /** {@index "a
     * b" c} @d */
    int a5 = 0;

    /** {@systemProperty
     * a} @b */
    int a6 = 0;

    /** {@value
     * "%d"} @b */
    int a7 = 0;

    /** {@value "a
     * b" #a} @b */
    int a8 = 0;

    /** {@value
     * #a} @b */
    int a9 = 0;

    /** {@snippet a=b
     * c} @d */
    int a10 = 0;

    /** {@snippet a="
     * b"} @c */
    int a11 = 0;

    /** {@snippet a :
     * b} @c */
    int a12 = 0;

    /** {@snippet a=b
     * : c} @d */
    int a13 = 0;

    /** {@link
     * A} @b */
    int a14 = 0;

    /** <a b="{@link
     * 1}"> @c */
    int a15 = 0;

    /** <a b="{@systemProperty
     * c d}"> @e */
    int a16 = 0;

    /** <a b="{@snippet
     * c !}"> @d */
    int a17 = 0;

    /** <a b="{@value
     * 1}"> @c */
    int a18 = 0;
}

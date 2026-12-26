interface A {
    /** <![CDATA[a
     * b]]> @c */
    int a1 = 0;

    /** <!-- a
     * b --> @c */
    int a2 = 0;

    /** <!doctype a
     * b> @c */
    int a3 = 0;

    /** <a b='c
     * d'> @c */
    int a4 = 0;

    /** <a b=c
     * d> @c */
    int a5 = 0;

    /** <a
     * b /> @c */
    int a6 = 0;

    /** </a
     * > @c */
    int a7 = 0;

    /** <a b="
     * c {@docRoot} d"> @e */
    int a8 = 0;

    /** <a b="
     * c &amp; d"> @e */
    int a9 = 0;

    /** <a b="
     * c { d"> @e */
    int a10 = 0;

    /** <a b="
     * c } d"> @e */
    int a11 = 0;

    /** <a b="{@code
     * c}"> @d */
    int a12 = 0;

    /** <a b="{@code c
     * d}"> @e */
    int a13 = 0;

    /** <a b="
     * c @ d"> @e */
    int a14 = 0;

    /** <a b="
     * @ d"> @e */
    int a15 = 0;

    /** <a b="
     * *@/"> @e */
    int a16 = 0;

    /** {@link A <a
     * b> @c} */
    int a17 = 0;

    /** {@link A <a b="
     * c"> @d} */
    int a18 = 0;

    /** <a
     * b @c */
    int a19 = 0;
}

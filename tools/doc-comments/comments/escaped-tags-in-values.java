interface A {
    /** <a b="{@@c &amp; d"> */
    int a1 = 0;

    /** <a b="x{@@c d"> */
    int a2 = 0;

    /** <a b="{@@c d {@@e"> */
    int a3 = 0;

    /** <a b="{@@"> <a b="{@@ "> */
    int a4 = 0;

    /** {@@c &amp; d} {@@ */
    int a5 = 0;

    /** {@link A {@@c d} e} {@link A {@@ b <b> c}} */
    int a6 = 0;

    /** <a b="{@@c {@code d} e"> */
    int a7 = 0;

    /** <a b='{@@é'> */
    int a8 = 0;

    /** <a b="{@@c {d} e"> <a b="{@@} c"> <a b="{@@{c}"> */
    int a9 = 0;
}

interface A {
    /** {@snippet a: b} {@snippet : b} {@snippet -a=b} {@snippet a='b} c */
    int a1 = 0;

    /** {@snippet a=b`c} {@snippet "a"} {@snippet a=b} {@snippet a=} {@snippet a= b='' c} */
    int a2 = 0;

    /** {@snippet :
     * a {b c} d */
    int a3 = 0;
}

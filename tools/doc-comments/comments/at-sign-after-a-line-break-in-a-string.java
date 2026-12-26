interface A {
    /** @see
     * "a @b"
     * @see "a
     * b @c" d */
    int a1 = 0;

    /** {@value
     * "a @b" #c} */
    int a2 = 0;

    /** {@index
     * "a @b" c} */
    int a3 = 0;
}

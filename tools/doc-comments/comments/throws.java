interface A {
    /** a
     * @throws A b
     * @throws a.b.C
     * @throws int b
     * @throws A<B> c
     * @throws A[] c
     * @exception A b
     * @throws A
     *   b
     * @throws
     *   A b
     */
    int a1 = 0;

    /** a
     * @throws
     * @exception
     * @throws 1 b
     * @throws {@link A} b
     * @throws A, b
     */
    int a2 = 0;
}

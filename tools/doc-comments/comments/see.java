interface A {
    /** a
     * @see A
     * @see a.b.C#d(int, char[]) a label
     * @see A#b(int,
     *   int) label
     * @see A#b (int)
     * @see #b
     * @see int
     * @see "a b"
     * @see "a
     *   b"
     * @see ""
     * @see <a href="x">y</a> z
     * @see <b
     */
    int a1 = 0;

    /** a
     * @see
     * @see "a
     * @see "a" b
     * @see "a \" b"
     * @see 1
     * @see A.
     * @see A, B
     * @see {@code a}
     * @see http://a.b/c
     * @see 'a'
     */
    int a2 = 0;
}

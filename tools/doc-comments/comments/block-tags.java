interface A {
    /** @author me */
    int a1 = 0;

    /** a
     *
     *   @since x
     *
     *@since y
     * z
     * *@since not
     * @deprecated
     */
    int a2 = 0;

    /** <pre>
     * @since x
     * </pre>
     */
    int a3 = 0;

    /** @author a, <b>b</b>
     * @deprecated a {@link A}
     * @return a
     * b
     * @return
     * @serial a
     * @serial
     * @serialData a
     * @since
     * @version 1
     * @version
     * @author
     */
    int a4 = 0;
}

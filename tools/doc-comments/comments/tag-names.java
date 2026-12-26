interface A {
    /** {@foo(x) y} {@foo<b> y} {@foo@x y} {@foo*x y} {@foo{x} y} {@é.à y} */
    int a1 = 0;

    /** {@code.x y} {@code-x y} {@link:A b} {@index-a b} {@docRoot.x} {@index<b> c} {@code<b> c} {@link#a} */
    int a2 = 0;

    /** a
     * @foo<b> y
     * @foo{x} y
     * @foo@x y
     * @param(x) y
     * @paramx y
     * @return.x y
     * @return<b> y
     * @return{@code x} y
     * @since-x y
     * @see(x) y
     */
    int a3 = 0;
}

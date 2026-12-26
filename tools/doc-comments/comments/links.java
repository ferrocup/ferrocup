interface A {
    /** {@link A} {@link a.b.C#d label} {@link A
     * b} {@link
     * A} {@linkplain A#b(int, String...) c d} */
    int a1 = 0;

    /** {@link A <b>x</b> y} {@link A &foo < >} {@link A {b} c} */
    int a2 = 0;

    /** {@link} {@link } {@link 1} {@link(x)} {@link {@code a}} {@link <a>} */
    int a3 = 0;
}

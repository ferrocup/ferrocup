interface A {
    /** {@value #a bcd} {@value #a {b} c} {@value A} {@systemProperty a-b} {@systemProperty a b} */
    int a1 = 0;

    /** {@index} {@systemProperty} {@link A. b} {@link A#b(} c} d */
    int a2 = 0;

    /** {@docRoot a {b} c} d {@inheritDoc a {b} c} d {@docRoot a
     * @since b} c */
    int a3 = 0;

    /** {@foo a
     * @since b} c {@summary a
     * @since b} c */
    int a4 = 0;
}

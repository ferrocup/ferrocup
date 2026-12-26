interface A {
    /** {@index a{b}c d} {@index a{b c} d} {@index a}b} {@index a{{b}c}d e} */
    int a1 = 0;

    /** {@index a{@b}c d} {@index a{@b}{c}} {@index a{c}{@b}d} {@value %a{b}c #d} */
    int a2 = 0;

    /** @spec a{b}c d
     * @spec a}b c
     * @spec a{b c
     * @spec a{b}
     * @spec } a */
    int a3 = 0;
}

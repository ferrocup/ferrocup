interface A {
    /** @param a  x <b> y </b> z */
    int a1 = 0;

    /** @see <a href='x'> y </a> z */
    int a2 = 0;

    /** <a b=" c "> */
    int a3 = 0;

    /** @return  a  <b> c */
    int a4 = 0;

    /** {@return  a  <b> c } */
    int a5 = 0;

    /** {@summary  a  <b> c } */
    int a6 = 0;

    /** {@code  a  } */
    int a7 = 0;

    /** @x } a */
    int a8 = 0;

    /** @x {@foo }  a {@code b} } c */
    int a9 = 0;

    /** @x &amp; } a */
    int a10 = 0;
}

class A /* a
         * b */ extends B {}

interface F
    extends // a
        G,
        H {}

interface I
    extends J, /* a */
        K,
        // b
        L /* c */ {}

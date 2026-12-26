/** record */
record A(/** component */ int a) {
    /** compact constructor */
    A {}
    /** another constructor */
    A() { this(1); }
    void b() {
        /** local record */
        record B() {}
        /** local enum */
        enum C { /** constant */ D }
        /** local interface */
        interface E {}
    }
}

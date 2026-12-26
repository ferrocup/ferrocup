class A {
    /// A {@code x} and {@literal @} and {@code {y}}.
    int f0;

    /// A {@link String} and {@linkplain String#length() the *length*}.
    int f1;

    /// A {@code x
    /// y} over two lines, and {@link
    /// String
    /// label}.
    int f2;

    /// {@summary First {@code x}.} Then {@index "a b" c} and {@systemProperty a.b}.
    int f3;

    /// {@return a *b* {@code c}}
    int f4;

    /// {@docRoot} {@inheritDoc} {@value} {@value #f1} {@unknown a {b} c}
    int f5;

    /// {@snippet a=b file="C.java"} and {@snippet :
    ///    // code
    ///      more {}
    ///   }
    int f6;

    /// {@snippet lang=java :
    /// @param in {@code x}
    /// }
    int f7;

    /// A { brace } and } and {.
    int f8;

    /// Mail a@b.c and @param in a line.
    int f9;
}

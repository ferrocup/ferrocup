class A {
    /// A `{@code x}` and ``{@code `y}`` and `z`.
    int f0;

    /// A ` b {@code c` d} e.
    int f1;

    /// A `b
    /// {@code c}` d.
    int f2;

    /// A `` b ` {@code c} `` d ``` {@code e} ``.
    int f3;

    /// A ``` b `` {@code c} `` d.
    int f4;

    /// A ` b {@code c}.
    int f5;

    /// {@code a `} b` {@code c}
    int f6;

    /// A `b
    /// @param c d` {@code e}
    int f7;

    /// `a
    /// @param c d
    int f8;

    /// A `@param`
    /// `@param`
    int f9;

    /// {@link A `}` {@code b} `{@code c}`}
    int f10;

    /// {@link A ` } b` c {@code d}
    int f11;

    /// A `a\` {@code b} `
    int f12;
}

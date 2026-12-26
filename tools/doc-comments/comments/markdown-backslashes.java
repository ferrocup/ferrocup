class A {
    /// A \{@code x} and \\{@code x} and \\\{@code x}.
    int f0;

    /// A \`{@code x}` and \\`{@code x}`.
    int f1;

    /// A \
    /// {@code x}
    int f2;

    /// A \
    /// @param a
    int f3;

    /// A \b
    /// @param a
    int f4;

    /// \@param a
    int f5;

    /// A \
    /// \
    /// b {@code c}
    int f6;

    /// {@link A \} b} {@code \} b}
    int f7;
}

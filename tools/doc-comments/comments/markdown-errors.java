class A {
    /// A {@code x
    int f0;

    /// A {@link A b
    ///
    /// @param a b
    int f1;

    /// A {@link A b {@code c}
    /// @param a b
    int f2;

    /// A {@ b} and {@link} and {@link <} c
    int f3;

    /// @param
    /// @throws
    /// @see
    /// @param <a
    int f4;

    /// @
    /// @ a
    /// @1 b
    int f5;

    /// @see A( b
    /// {@code c}
    /// @see A#(
    /// ```
    /// @param
    /// ```
    int f6;

    /// {@docRoot a} {@value a b} {@index} {@systemProperty}
    int f7;

    /// {@return a ` b} c
    int f8;

    /// @unknown {@code
    /// @param a b
    int f9;
}

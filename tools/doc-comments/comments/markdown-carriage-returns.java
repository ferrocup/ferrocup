class A {
    /// Text of one line.
    int f0;

    /// Text of
    /// two lines.
    int f1;

    ///No white space
    ///after the marks.
    int f2;

    ///  Two
    /// and one.
    int f3;

    ///      Six.
    ///   Two.
    ///    Three.
    int f4;

    //// Text after four.
    int f5;

    ///
    ///
    /// After empty lines.
    int f6;

    /// 
    ///   
    ///   After blank lines.
    int f7;

    /// Before empty lines.
    ///
    ///
    ///
    int f8;

    /// A {@code x} and {@literal @} and {@code {y}}.
    int f9;

    /// A {@link String} and {@linkplain String#length() the *length*}.
    int f10;

    /// A {@code x
    /// y} over two lines, and {@link
    /// String
    /// label}.
    int f11;

    /// Text.
    ///
    /// ```
    /// {@code x}
    /// @param a b
    /// ```
    /// {@code y}
    /// @param a b
    int f12;

    /// ~~~ java
    /// {@code x}
    /// ```
    /// ~~~~
    /// {@code y}
    int f13;

    /// Text.
    /// @param a the *a*
    /// @param <T> the `T`
    ///   and more
    /// @return b {@code c}
    int f14;

    /// @since 1
    /// @author A B
    ///   @deprecated {@link A}
    int f15;

    /// Text
    /// @see String
    /// @see String#length() the length
    /// @see "a string"
    /// @see <a href="b">c</a>
    /// @see <a href="b">c</a>
    ///      more
    int f16;
}

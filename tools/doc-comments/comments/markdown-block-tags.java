class A {
    /// Text.
    /// @param a the *a*
    /// @param <T> the `T`
    ///   and more
    /// @return b {@code c}
    int f0;

    /// @since 1
    /// @author A B
    ///   @deprecated {@link A}
    int f1;

    /// Text
    /// @see String
    /// @see String#length() the length
    /// @see "a string"
    /// @see <a href="b">c</a>
    /// @see <a href="b">c</a>
    ///      more
    int f2;

    /// @throws A if
    /// @throws B
    /// @exception C
    /// if {@code c}
    int f3;

    /// @unknown
    /// @unknown a
    ///
    /// b
    ///
    /// @unknown.b c
    int f4;

    /// @serialField a B c
    /// @spec a b
    /// @hidden
    /// @provides A b
    int f5;

    /// @param a @param b
    /// @return
    /// c
    int f6;

    /// @unknown
    /// a
    /// @unknown 
    ///   b
    /// @unknown
    ///
    /// c
    int f7;

    /// @see "a" @see "b"
    /// @see "a" b
    /// @see "a" - @see "b"
    int f8;

    /// <div>
    /// @param a b
    /// </div>
    int f9;

    /// # Heading
    /// @param a # b
    /// @param c d
    /// ***
    int f10;
}

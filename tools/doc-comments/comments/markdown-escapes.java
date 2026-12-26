class A {
    /// @@param a
    /// @* b
    /// @ c
    int f0;

    /// a *@/ b *@/
    /// /@/ and @@ and @*
    int f1;

    /// {@@code x} {@@@ {@link A {@@b}}
    ///     @@c
    int f2;

    /// @param a @@b
    /// @@c
    ///   @*d
    int f3;
}

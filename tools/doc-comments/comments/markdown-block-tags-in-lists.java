class A {
    /// - a
    /// - @param a b
    /// - c
    int f0;

    /// 1. @param a b
    /// + @param c d
    ///   * @param e f
    /// 12) @param g h
    /// -  @param i j
    int f1;

    /// -@param a
    /// 1234567890. @param a
    /// > @param a
    /// # @param a
    int f2;

    /// -  - @param a b
    /// 1. - @param c d
    int f3;

    /// - @@param a
    /// - @* b
    int f4;

    /// - @unknown a
    ///   b
    ///
    ///       c {@code d}
    ///   @unknown
    ///       e {@code f}
    int f5;

    /// @ a
    /// - @param b c
    /// @ 1. d
    ///   2. @param e f
    int f6;
}

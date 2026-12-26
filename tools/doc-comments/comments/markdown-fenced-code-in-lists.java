class A {
    /// - ```
    ///   {@code x}
    ///   ```
    ///   {@code y}
    int f0;

    /// - a
    ///
    ///   ```
    ///   {@code x}
    ///
    ///   {@code y}
    ///   ```
    ///   {@code z}
    int f1;

    /// - ```
    ///   {@code x}
    /// {@code y}
    int f2;

    /// - ```
    ///   {@code x}
    /// ```
    /// {@code y}
    int f3;

    /// 1. ~~~
    ///    {@code x}
    /// - {@code y}
    int f4;

    /// - ```
    ///   a
    /// ` {@code x} `
    int f5;
}

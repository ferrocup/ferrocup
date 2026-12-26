class A {
    /// >~~~
    /// >{@code x}
    /// >~~~
    /// >{@code y}
    /// {@code z}
    int f0;

    /// >```
    /// > @param a b
    /// @param a b
    int f1;

    /// >>~~~
    /// >>{@code x}
    /// >{@code y}
    int f2;

    /// >~~~
    ///     {@code x}
    ///     {@code y}
    int f3;

    /// >~~~
    ///
    ///     {@code x}
    int f4;

    /// - >~~~
    ///   >{@code x}
    /// >{@code y}
    int f5;

    /// > ~~~
    /// >{@code x}
    int f6;

    /// > a `b
    /// >~~~
    /// >{@code x}`
    int f7;
}

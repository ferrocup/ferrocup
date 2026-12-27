class A {
    /// ## The ` character
    /// @param a `x`
    int f0;

    /// ## The ` character
    /// Use {@code `} here.
    int f1;

    /// # `` a
    /// b
    ///   c {@code d}`` {@code e}
    int f2;

    /// ```
    /// a
    /// ``` ` b
    /// {@code c}`
    /// @param d e
    int f3;

    /// - # ` a
    ///   b {@code c}`
    ///   {@code d}
    int f4;

    /// - # ` a
    /// b {@code c}`
    int f5;

    /// - ```
    ///   a
    ///   ``` ` b
    /// {@code c}`
    int f6;

    /// # ` a
    ///     b
    /// c {@code d}`
    int f7;

    /// # ` a
    ///     {@code b}`
    int f8;

    /// - # ` a
    ///       b
    ///   c {@code d}`
    int f9;

    /// # ` a
    /// b
    ///     c {@code d}`
    int f10;

    /// # ` a
    /// b` c
    ///     {@code d}
    int f11;

    /// # ``` a
    /// b
    /// ```
    ///     {@code c}
    int f12;

    /// # ` a
    ///
    /// b {@code c}`
    int f13;

    /// # ` a
    /// # b {@code c}`
    int f14;

    /// # ` a
    /// - b {@code c}`
    int f15;

    /// # ` a
    /// > b {@code c}`
    int f16;

    /// # ` a
    /// ***
    /// b {@code c}`
    int f17;

    /// # ` a
    /// b
    ///
    /// c {@code d}`
    int f18;

    /// {@link A # ` b
    /// c {@code d}`}
    int f19;

    /// ## The ` and `` marks
    ///     @Override
    ///     void f();
    ///
    /// Text.
    int f20;

    /// ## The ` and `` marks
    ///     a {@code x}
    /// ## Next
    int f21;

    /// ## The `` mark
    ///     @Override
    ///     void f();
    int f22;

    /// ## The `` mark
    ///     int a; // {@code x}
    int f23;

    /// ## The ` mark
    ///     a {@code x}
    /// Text.
    int f24;

    /// ## The `` mark
    ///     a {@code x}
    /// Text.
    int f25;

    /// ## The ``` mark
    ///     a {@code x}
    ///
    /// Text.
    int f26;

    /// ## The ``` mark
    ///     a {@code x}
    /// Text.
    ///
    /// Text.
    int f27;

    /// ## The `` mark
    ///     a {@code x}
    /// - b
    int f28;

    /// ## The ```` mark
    ///     a {@code x}
    ///     b
    /// ***
    /// c
    int f29;

    /// ## The `` mark
    ///     a {@code x}
    /// ~~~
    /// b
    /// ~~~
    int f30;

    /// ## The ``` mark
    ///     a {@code x}
    /// ~~~
    /// b
    /// ~~~
    int f31;

    /// ## The `` mark
    ///     a {@code x}
    /// > b
    int f32;

    /// ## The ``` mark
    ///     a {@code x}
    /// > b
    ///
    /// c
    int f33;

    /// ## The ````` mark
    ///     a {@code x}
    /// > b
    ///
    /// c
    int f34;

    /// ## The `` mark
    ///     - a {@code x}
    ///     # b
    /// c
    int f35;

    /// ## The `` mark
    ///     - a {@code x}
    ///     # b
    /// # c
    int f36;

    /// ```
    /// a
    /// ``` ``
    ///     b {@code x}
    ///     c
    int f37;

    /// ```
    /// a
    /// ``` ``
    ///     b {@code x}
    /// c
    int f38;

    /// - # ``
    ///       a {@code x}
    ///   b
    int f39;

    /// - # ``
    ///       a {@code x}
    ///
    ///   b
    int f40;

    /// # b ` b `` c
    ///     d
    /// e {@code x}`` {@code y}
    int f41;

    /// # b ` b `` c
    ///     d
    /// {@code x}
    int f42;

    /// # `` b ` c
    ///     d {@code x}
    /// e
    int f43;

    /// # `` b ` c
    ///     d {@code x}
    ///     e
    /// f
    int f44;

    /// # ` a `` b `` c
    ///     d {@code x}
    /// e
    int f45;

    /// # `` b
    ///     c ` {@code x}
    ///     d {@code y}
    /// e
    int f46;

    /// # `` b
    ///     c {@code x}
    /// d ` {@code y}
    int f47;

    /// ## The ` and ``` marks
    ///     @Override
    ///     void f();
    /// ```java
    /// {@code d}
    /// ```
    int f48;

    /// ## The ```` mark
    ///     a ```` {@code x}
    /// ```java
    /// {@code d}
    /// ```
    int f49;

    /// ## The `` and ``` marks
    ///     ```java
    ///     {@code x}
    ///     ```
    /// Text {@code d}.
    int f50;
}

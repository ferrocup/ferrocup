class A {
    /// Text.
    ///
    /// ```
    /// {@code x}
    /// @param a b
    /// ```
    /// {@code y}
    /// @param a b
    int f0;

    /// ~~~ java
    /// {@code x}
    /// ```
    /// ~~~~
    /// {@code y}
    int f1;

    /// ``` a ` b
    /// {@code x}
    int f2;

    /// ~~~ a ` b
    /// {@code x}
    int f3;

    ///    ```
    /// {@code x}
    ///        ```
    /// {@code y}
    int f4;

    /// ````
    /// {@code x}
    /// ```
    /// {@code y}
    /// ````
    /// {@code z}
    int f5;

    /// ```
    /// {@code x}
    ///
    /// @param a b
    int f6;

    /// a
    /// ```
    /// {@code x}
    /// ``` b {@code y}
    /// {@code z}
    int f7;

    /// ```
    /// a
    /// ``` @param a b
    int f8;

    /// @param a ```
    /// {@code x}
    /// ```
    /// {@code y}
    int f9;

    /// {@link A ```
    /// } {@code x}
    /// ```} {@code y}
    int f10;

    /// {@code a} ```
    /// {@code x}
    int f11;

    /// > ```
    /// > {@code x}
    /// > ```
    int f12;
}

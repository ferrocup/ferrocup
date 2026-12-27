interface A {
    /// [हिन्दी#a], [A#หนึ่ง], [b][café.B] and [A#€x(หนึ่ง\[\])]
    int a1 = 0;

    /// [a²], [Ⓐ], [́a], [A#a①] and [b][٣a]
    int a2 = 0;

    /// [𝒳#𝒳], [a\u200bb], [cl\u200bass] and [A#i\u200bnt]
    int a3 = 0;

    /// [A ́], [A €], [A ²], [A#b(int €)], [A#b(int ́)] and [हिन्दी #a]
    int a4 = 0;

    /// {@link हिन्दी#a} and {@link a²}
    ///
    /// @param café a
    /// @param <หนึ่ง> b
    /// @param b𝒳 c
    /// @param 𝒳 d
    int a5 = 0;

    /// @see 𝒳
    /// @see a𝒳
    /// @see #𝒳
    int a6 = 0;
}

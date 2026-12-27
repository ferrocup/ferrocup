interface A {
    /// [String] [String][] [the text][String]
    int a1 = 0;

    /// [String#length()] [#a] [f(int, String b)] [java.base/java.lang.String] [java.base/]
    int a2 = 0;

    /// [String\[\]] [t][f(int\[\], A\[\]\[\])] [A\[ \]] [A\[]
    int a3 = 0;

    /// [List<String>] [A#b(List<? extends C>)] [int] [void]
    int a4 = 0;

    /// [ A ] [A #b] [ A . B # c ( int ) ] [f(int,
    /// int)]
    int a5 = 0;

    /// [ #a] [A#b() ] [a/ ] [ A#b]
    int a6 = 0;

    /// > [f(int,
    /// > int)]
    int a7 = 0;

    /// > [A
    /// > .B]
    int a8 = 0;

    /// [a b] [a.] [1a] [`a`] [*a*] [class] [A#class] [var] [var()]
    int a9 = 0;

    /// [A##b-c] [##b] [t][A##b c] [A##b(c)d]
    int a10 = 0;

    /// [A [B] c] [A [B][C] d][E]
    int a11 = 0;

    /// [A][B][C]
    int a12 = 0;

    /// [A{@code b}] [a {@code b}][C]
    int a13 = 0;

    /// ![A] ![b][A]
    int a14 = 0;

    /// [A](b) [A][b.] [A]: c
    int a15 = 0;

    /// [A]
    ///
    /// [a]: b
    int a16 = 0;

    /// \[A] [A\] \[A\] b
    int a17 = 0;

    /// {@code [A]} {@link B [C]} `[D]`
    int a18 = 0;

    /// [A#b(@C int)]
    int a19 = 0;

    /// [a/ #b] [a/ ##b] [a/ B] [a/#b]
    int a20 = 0;

    /// [a [B] c](d) [a [B] c][1d] [[B]](d) [a [B] [b](c) d](e)
    ///
    /// [1d]: e
    int a21 = 0;

    /// [![A] b][C][D] [![A]][C] [![A][B] c][C][D] [a ![b [A]][B] c][C][D]
    int a22 = 0;

    /// ![B][C][D] ![B][C][1d] ![t][A](d) ![A][](d) ![t][A][1d](d)
    ///
    /// [1d]: e
    int a23 = 0;

    /// ![t][1d](d) [![t][A] b][C] ![a [B] c][D](d) ![a [B] c][D]
    ///
    /// [1d]: e
    int a24 = 0;
}

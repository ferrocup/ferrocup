interface A {
    /// [_a_] [__a__] [___a___] [_a_b_]
    int a1 = 0;

    /// [_a_.B] c [__a__#b] [_a_#b_c] [_a_#b(_c_ d)] [_a_##b_c_]
    int a2 = 0;

    /// [_a_][] ![_a_] ![_a_.B][]
    int a3 = 0;

    /// [ _a_ ] [_a_ .B] [_a_
    /// .B] [_a_\[\]]
    int a4 = 0;

    /// [t][_a_] [A#_a_] [#_a_] [java.base/_a_]
    int a5 = 0;

    /// [![_a_] b][C] [x [_a_] y](d)
    int a6 = 0;

    /// > - [_a_
    /// >   #b]
    int a7 = 0;
}

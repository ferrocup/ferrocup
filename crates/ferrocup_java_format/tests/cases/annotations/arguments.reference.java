@A(1)
@A(a = 1)
@A(a = 1, b = @B, c = @C(d = 2, e = 3))
@A({1, 2})
@A(a = {1, 2})
@A(
    a = {1, 2},
    b = 3)
@A({})
@A(
    @B(
        a = {1},
        b = 2))
@A(
    aaaaaaaaaaaaaaaaaaaaaaaaaaaa = 1,
    bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb = 2,
    cccccccccccccccc = 3)
@A(
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
@A(
    aaaaaaaaaaaaaaaaaaaaa =
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
@A(
    aaaaaaaaaaaaaaaa =
        @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(cccccccccccccccccc = 1, dddddddddddddddddddddd = 2))
@A(
    a = 1, // b
    c = 2)
@A(
    // d
    a = 1)
@A(/* e= */ 1)
@A(a /* f */ = /* g */ 1 /* h */)
@a.b.C
@a.b // d
    .C
class D {}
